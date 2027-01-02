//! (#1536) what the GPT of a cell in no sandbox left running is ended before Claude is there, or both change the same folder. In
//! kit's sandbox a program is known by that (fence::end_left); here only one that shows it is from this cell: it was under Codex as
//! that was ended, or has KIT_TAB in its own environment. What does not show it (a Mac tells nothing of its own programs: sh, sleep)
//! and is in the cell's folder with no parent may be another terminal's: it is named to who comes next and left alone, as is what
//! others may be using (adb, an emulator, hc, a shared ssh). Only what began while that GPT was there.
use crate::sh::Sh;
use std::path::PathBuf;

/// ctx/gpt-swap/.open/<tab>: a GPT was opened there in no sandbox (when; then what was under it, pid and start, a line each)
fn file(sh: &Sh, id: &[u8]) -> PathBuf {
    sh.conf.join("ctx/gpt-swap/.open").join(crate::sh::p(id))
}
/// kit's own note that tab ID's GPT is in no sandbox: written as it is opened
pub(crate) fn is_open(sh: &Sh, id: &[u8]) -> bool {
    !id.is_empty() && file(sh, id).is_file()
}
/// that, or that it is in one. False: not written
pub(crate) fn opened(sh: &Sh, id: &[u8], open: bool) -> bool {
    let f = file(sh, id);
    if !open {
        return !f.exists() || crate::nf::remove_file(f).is_ok();
    }
    // (one opened anew: what the one before it left is still to be ended)
    f.is_file() || crate::nf::create_dir_all(f.parent().unwrap_or(&f)).and_then(|_| crate::nf::write(f, format!("{}\n", sh.now()))).is_ok()
}

struct Proc {
    pid: i32,
    ppid: i32,
    start: i64,
    name: String,
}
/// not one cell's alone, or kit's and the terminal's own
fn shared(n: &str) -> bool {
    matches!(n, "hc" | "adb" | "kit" | "kit-rs" | "ssh" | "tmux" | "screen" | "sccache") || ["herdr", "qemu", "emulator", "crashpad"].iter().any(|x| n.starts_with(x))
}
/// what is under PID, but what is shared and what is under that
fn below(t: &[Proc], pid: i32) -> Vec<(i32, i64)> {
    let (mut o, mut q) = (Vec::new(), vec![pid]);
    while let Some(x) = q.pop() {
        for p in t.iter().filter(|p| p.ppid == x && p.pid != pid && !shared(&p.name)) {
            if !o.contains(&(p.pid, p.start)) {
                o.push((p.pid, p.start));
                q.push(p.pid);
            }
        }
    }
    o
}
/// PID and what started it, up to the first
fn above(t: &[Proc], pid: i32) -> Vec<i32> {
    let mut v = vec![pid];
    while let Some(p) = t.iter().find(|p| Some(&p.pid) == v.last()).map(|p| p.ppid).filter(|p| *p > 1 && !v.contains(p)) {
        v.push(p);
    }
    v
}
/// tab ID's GPT, process PID, is about to be ended: what is under it now is written down
pub(crate) fn note(sh: &Sh, id: &[u8], pid: &[u8]) {
    if !is_open(sh, id) {
        return;
    }
    let (Ok(pid), Some(t)) = (crate::sh::s(pid).parse(), procs()) else { return };
    let l: String = below(&t, pid).iter().map(|(p, s)| format!("{p} {s}\n")).collect();
    let f = file(sh, id);
    let first = crate::nf::read_to_string(&f).unwrap_or_default().lines().next().unwrap_or_default().to_string();
    let _ = crate::nf::write(f, format!("{first}\n{l}"));
}
/// what tab ID's GPT left: those ended; those named and left alone, each with why. Err: some do not end, or the list cannot be read
pub(crate) fn end(sh: &Sh, id: &[u8]) -> Result<(Vec<String>, Vec<String>), String> {
    let f = file(sh, id);
    let Ok(d) = crate::nf::read_to_string(&f) else { return Ok(Default::default()) };
    let mut l = d.lines();
    let since: i64 = l.next().and_then(|x| x.parse().ok()).unwrap_or(i64::MAX);
    let noted: Vec<(i32, i64)> = l.filter_map(|x| x.split_once(' ')).filter_map(|(p, s)| Some((p.parse().ok()?, s.parse().ok()?))).collect();
    let own = sh.tab_get(id, b"dir");
    let own = std::fs::canonicalize(crate::sh::p(&own)).ok().filter(|d| d.as_path() != crate::sh::p(&crate::run::home()));
    let (want, me) = (crate::sh::cat(&[b"KIT_TAB=", id]), std::process::id() as i32);
    let (mut was, mut kept): (Vec<String>, Vec<String>) = Default::default();
    for n in 0..40 {
        let t = procs().ok_or("讀不到這台在跑的程式，不知道 GPT 有沒有留下程式")?;
        let mine = above(&t, me);
        let in_shared = |x: i32| above(&t, x)[1..].iter().any(|u| t.iter().any(|p| p.pid == *u && shared(&p.name)));
        let mut go: Vec<i32> = Vec::new();
        for p in t.iter().filter(|p| !mine.contains(&p.pid)) {
            let its = if noted.contains(&(p.pid, p.start)) { Some(true) } else if p.start >= since { told(p.pid, &want) } else { Some(false) };
            let why = match its {
                Some(true) if shared(&p.name) => "別格可能也在用",
                Some(true) => "",
                None if p.ppid == 1 && !shared(&p.name) && own.as_ref().is_some_and(|o| cwd(p.pid).is_some_and(|d| d.starts_with(o))) => "在這格的資料夾裡，看不出是誰開的",
                _ => continue,
            };
            if in_shared(p.pid) {
                continue;
            }
            if !why.is_empty() {
                let x = format!("{}（{}，{why}）", p.name, p.pid);
                if !p.name.starts_with("kit") && !kept.contains(&x) {
                    kept.push(x);
                }
                continue;
            }
            go.push(p.pid);
            go.extend(below(&t, p.pid).into_iter().map(|x| x.0).filter(|x| !mine.contains(x)));
        }
        go.sort_unstable();
        go.dedup();
        if go.is_empty() {
            let _ = crate::nf::remove_file(f);
            return Ok((was, kept));
        }
        for pid in &go {
            let x = format!("{}（{pid}）", t.iter().find(|p| p.pid == *pid).map_or("", |p| &p.name));
            if !was.contains(&x) {
                was.push(x);
            }
            // (as fence::end_in: asked first, killed from the second second on)
            if n == 0 || n >= 10 {
                crate::relaunch::kill(*pid, if n < 10 { 15 } else { 9 });
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(format!("GPT 開的程式結束不了：{}", was.join("、")))
}
#[cfg(target_os = "macos")]
use crate::ps_mac::{cwd, told};
#[cfg(target_os = "macos")]
fn procs() -> Option<Vec<Proc>> {
    let v: Vec<Proc> = crate::ps_mac::mine().into_iter().map(|(pid, ppid, start, name)| Proc { pid, ppid, start, name }).collect();
    (!v.is_empty()).then_some(v)
}

/// PID was started with WANT in its environment (asked for that one name alone: nothing else of it is kept or said). None: cannot be read
#[cfg(target_os = "linux")]
fn told(pid: i32, want: &[u8]) -> Option<bool> {
    crate::nf::read(format!("/proc/{pid}/environ")).ok().map(|d| d.split(|&c| c == 0).any(|x| x == want))
}
#[cfg(target_os = "linux")]
fn cwd(pid: i32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}
#[cfg(target_os = "linux")]
fn procs() -> Option<Vec<Proc>> {
    use std::os::unix::fs::MetadataExt;
    let boot: i64 = crate::nf::read_to_string("/proc/stat").ok()?.lines().find_map(|l| l.strip_prefix("btime "))?.trim().parse().ok()?;
    let me = std::fs::metadata("/proc/self").ok()?.uid();
    let v: Vec<Proc> = crate::nf::read_dir("/proc").ok()?.flatten().filter_map(|e| {
        let pid = e.file_name().to_str()?.parse().ok()?;
        e.metadata().ok().filter(|m| m.uid() == me)?;
        let d = crate::nf::read_to_string(e.path().join("stat")).ok()?;
        let (a, b) = (d.find('(')?, d.rfind(')')?);
        let f: Vec<&str> = d[b + 1..].split_whitespace().collect();
        // (a dead one nobody waited for: nothing to end)
        (f.first() != Some(&"Z")).then_some(())?;
        // (its start is in hundredths of a second since the boot, both rounded down: a second given)
        Some(Proc { pid, ppid: f.get(1)?.parse().ok()?, start: boot + f.get(19)?.parse::<i64>().ok()? / 100 + 1, name: d[a + 1..b].into() })
    }).collect();
    (!v.is_empty()).then_some(v)
}

#[cfg(test)]
mod t {
    use super::*;
    use std::process::{Command, Stdio};
    /// (stands for a program of nobody's system: a Mac shows what it was started with)
    #[test]
    #[ignore]
    fn sleeps() {
        std::thread::sleep(std::time::Duration::from_secs(120));
    }
    #[test]
    fn what_a_gpt_in_no_sandbox_left_is_ended_and_no_other() {
        let sh = Sh::new(std::fs::canonicalize(crate::os::mktemp_d("kit-left").unwrap()).unwrap());
        let (id, no) = (format!("l{}", std::process::id()), format!("m{}", std::process::id()));
        let own = sh.conf.join("own");
        crate::nf::create_dir_all(&own).unwrap();
        crate::nf::create_dir_all(sh.tab_dir(id.as_bytes())).unwrap();
        crate::nf::write(sh.tab_dir(id.as_bytes()).join("tab.tsv"), format!("dir\t{}\n", own.display())).unwrap();
        // (let go of: its shell is gone at once. TAB empty: a terminal of no cell)
        let go = |tab: &str, what: &str| -> i32 {
            let mut c = Command::new("sh");
            c.args(["-c", &format!("nohup {what} >/dev/null 2>&1 & echo $!")]).current_dir(&own).env("KIT_TAB", tab).env("ME", std::env::current_exe().unwrap()).stderr(Stdio::null());
            if tab.is_empty() {
                c.env_remove("KIT_TAB");
            }
            String::from_utf8_lossy(&c.output().unwrap().stdout).trim().parse().unwrap()
        };
        const PROG: &str = "\"$ME\" --ignored --exact left::t::sleeps";
        let alive = |p: i32| procs().unwrap().iter().any(|x| x.pid == p);
        let before = go(&id, PROG);
        std::thread::sleep(std::time::Duration::from_millis(3100));
        assert!(end(&sh, id.as_bytes()).unwrap().0.is_empty() && alive(before), "no GPT was open");
        assert!(opened(&sh, id.as_bytes(), true) && is_open(&sh, id.as_bytes()));
        // (all in the cell's folder: its own, another cell's, another terminal's, and a program of the system's there)
        let (left, others, his, plain) = (go(&id, PROG), go(&no, PROG), go("", PROG), go("", "sleep 120"));
        // (and one under it as it is ended, in another folder)
        let mut top = Command::new("sh").args(["-c", "cd /; sleep 300 & wait"]).env("KIT_TAB", "x").spawn().unwrap();
        let kid = (0..50).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            procs().unwrap().iter().find(|p| p.ppid == top.id() as i32).map(|p| p.pid)
        }).unwrap();
        note(&sh, id.as_bytes(), top.id().to_string().as_bytes());
        let _ = (top.kill(), top.wait());
        let (was, kept) = end(&sh, id.as_bytes()).unwrap();
        let now = [before, left, others, his, plain, kid].map(alive);
        for p in [before, others, his, plain] {
            crate::relaunch::kill(p, 9);
        }
        assert!(now == [true, false, true, true, true, false] && was.len() == 2 && !is_open(&sh, id.as_bytes()), "{now:?} {was:?} {kept:?}");
        // (Linux shows each one's: that one is known not to be the cell's)
        assert!(if cfg!(target_os = "macos") { matches!(&kept[..], [x] if x.contains(&format!("（{plain}，"))) } else { kept.is_empty() }, "{kept:?}");
        let _ = crate::nf::remove_dir_all(&sh.conf);
    }
}
