//! (#1536) what the GPT of a cell in no sandbox left running is ended before Claude is there, or both change the same folder. In
//! kit's sandbox a program is known by that (fence::end_left); here by what was under Codex as it was ended, and one that has
//! let go of it by the cell it is from: Linux, KIT_TAB in its environment; a Mac (which shows the environment of few), no parent and
//! the cell's own folder, where no other cell is. Only what began while that GPT was there. What others may be using (adb, an
//! emulator, hc, a shared ssh) is named and left; one that went to another folder on a Mac is not known.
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
/// what tab ID's GPT left: those ended; those named and left alone. Err: some do not end, or the list cannot be read
pub(crate) fn end(sh: &Sh, id: &[u8]) -> Result<(Vec<String>, Vec<String>), String> {
    let f = file(sh, id);
    let Ok(d) = crate::nf::read_to_string(&f) else { return Ok(Default::default()) };
    let mut l = d.lines();
    let since: i64 = l.next().and_then(|x| x.parse().ok()).unwrap_or(i64::MAX);
    let noted: Vec<(i32, i64)> = l.filter_map(|x| x.split_once(' ')).filter_map(|(p, s)| Some((p.parse().ok()?, s.parse().ok()?))).collect();
    let own = sh.tab_get(id, b"dir");
    let of = Of { id, own: &own, alone: alone(sh, id, &own) };
    let (jobs, me) = (jobs(), std::process::id() as i32);
    let (mut was, mut kept): (Vec<String>, Vec<String>) = Default::default();
    for n in 0..40 {
        let t = procs().ok_or("讀不到這台在跑的程式，不知道 GPT 有沒有留下程式")?;
        let mine = above(&t, me);
        let in_shared = |x: i32| above(&t, x)[1..].iter().any(|u| t.iter().any(|p| p.pid == *u && shared(&p.name)));
        let mut go: Vec<i32> = Vec::new();
        for p in t.iter().filter(|p| !mine.contains(&p.pid) && !jobs.contains(&p.pid)) {
            if !(noted.contains(&(p.pid, p.start)) || p.start >= since && of.its(p)) || in_shared(p.pid) {
                continue;
            }
            if shared(&p.name) {
                let x = format!("{}（{}）", p.name, p.pid);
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
/// no other cell with a program in it has its folder in OWN, or around it
fn alone(sh: &Sh, id: &[u8], own: &[u8]) -> bool {
    let inside = |a: &[u8], b: &[u8]| a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with(b"/"));
    own.len() > 1 && own != crate::run::home() && !crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| x != id).any(|x| {
        let d = sh.tab_get(&x, b"dir");
        !d.is_empty() && (inside(&d, own) || inside(own, &d)) && crate::relaunch::live_pid(sh, &x).is_some()
    })
}
/// tab ID, its folder, whether that is its alone
#[allow(dead_code)] // (Linux asks the first, a Mac the others)
struct Of<'a> {
    id: &'a [u8],
    own: &'a [u8],
    alone: bool,
}

#[cfg(target_os = "macos")]
impl Of<'_> {
    fn its(&self, p: &Proc) -> bool {
        let own = std::fs::canonicalize(crate::sh::p(self.own)).unwrap_or_else(|_| crate::sh::p(self.own).to_path_buf());
        p.ppid == 1 && self.alone && crate::ps_mac::cwd(p.pid).is_some_and(|d| d.starts_with(own))
    }
}
/// the services launchd keeps: no parent either, and nobody left them
#[cfg(target_os = "macos")]
fn jobs() -> Vec<i32> {
    let o = crate::sh::cmd_out("launchctl", &["list"]).unwrap_or_default();
    crate::sh::s(&o).lines().filter_map(|l| l.split('\t').next()?.parse().ok()).collect()
}
#[cfg(target_os = "macos")]
fn procs() -> Option<Vec<Proc>> {
    let v: Vec<Proc> = crate::ps_mac::mine().into_iter().map(|(pid, ppid, start, name)| Proc { pid, ppid, start, name }).collect();
    (!v.is_empty()).then_some(v)
}

#[cfg(target_os = "linux")]
impl Of<'_> {
    /// (asked for that one name alone: nothing else of it is kept or said)
    fn its(&self, p: &Proc) -> bool {
        let want = crate::sh::cat(&[b"KIT_TAB=", self.id]);
        crate::nf::read(format!("/proc/{}/environ", p.pid)).is_ok_and(|d| d.split(|&c| c == 0).any(|x| x == want))
    }
}
#[cfg(target_os = "linux")]
fn jobs() -> Vec<i32> {
    Vec::new()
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
    #[test]
    fn what_a_gpt_in_no_sandbox_left_is_ended_and_no_other() {
        let sh = Sh::new(std::fs::canonicalize(crate::os::mktemp_d("kit-left").unwrap()).unwrap());
        let (id, no) = (format!("l{}", std::process::id()), format!("m{}", std::process::id()));
        let (own, out) = (sh.conf.join("own"), sh.conf.join("out"));
        for (t, d) in [(&id, &own), (&no, &out)] {
            crate::nf::create_dir_all(d).unwrap();
            crate::nf::create_dir_all(sh.tab_dir(t.as_bytes())).unwrap();
            crate::nf::write(sh.tab_dir(t.as_bytes()).join("tab.tsv"), format!("dir\t{}\n", d.display())).unwrap();
        }
        // (let go of: its shell is gone at once)
        let go = |tab: &str, dir: &PathBuf| -> i32 {
            let o = Command::new("sh").args(["-c", "nohup sleep 300 >/dev/null 2>&1 & echo $!"]).current_dir(dir).env("KIT_TAB", tab).stderr(Stdio::null()).output().unwrap();
            String::from_utf8_lossy(&o.stdout).trim().parse().unwrap()
        };
        let alive = |p: i32| procs().unwrap().iter().any(|x| x.pid == p);
        let before = go(&id, &own);
        std::thread::sleep(std::time::Duration::from_millis(3100));
        assert!(end(&sh, id.as_bytes()).unwrap().0.is_empty() && alive(before), "no GPT was open");
        assert!(opened(&sh, id.as_bytes(), true) && is_open(&sh, id.as_bytes()));
        let (left, others) = (go(&id, &own), go(&no, &out));
        // (and one under it as it is ended, in another folder)
        let mut top = Command::new("sh").args(["-c", "cd /; sleep 300 & wait"]).env("KIT_TAB", "x").spawn().unwrap();
        let kid = (0..50).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            procs().unwrap().iter().find(|p| p.ppid == top.id() as i32).map(|p| p.pid)
        }).unwrap();
        note(&sh, id.as_bytes(), top.id().to_string().as_bytes());
        let _ = (top.kill(), top.wait());
        let (was, kept) = end(&sh, id.as_bytes()).unwrap();
        let now = [before, left, others, kid].map(alive);
        for p in [before, others] {
            crate::relaunch::kill(p, 9);
        }
        assert!(now == [true, false, true, false] && was.len() == 2 && kept.is_empty() && !is_open(&sh, id.as_bytes()), "{now:?} {was:?} {kept:?}");
        let _ = crate::nf::remove_dir_all(&sh.conf);
    }
}
