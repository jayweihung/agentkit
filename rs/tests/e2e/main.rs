//! kit's end-to-end tests, in sections (the names tests/sections.txt uses). A section written in Rust is rs/tests/e2e/sec/<name>.rs
//! (its pub fn run(&mut Ctx); build.rs lists them: adding one is adding its file); one not moved yet is the old script, run as
//! tests/run.sh and tests/run.ps1 run it (tests/sh/<name>.sh with bash; on Windows tests/ps/<name>.ps1 with PowerShell). The
//! output is theirs, so CI reads it as before: a line a section as it ends, each section's lines with [name] in front (FAIL:
//! [name] ...), the slowest, and last "kit: N passed, M failed" ("kit.ps1: ..." on Windows).
//!   cargo test --release --test e2e -- [<section>...] [-j N] [--list] [--steps] [--rs] [--keep] [--changed [<base>]] [--compare]
//!     -j N     N sections at once (the default: one per core)
//!     --list   the sections, a line each, nothing run (with --changed: those it picks, why on stderr)
//!     --changed [<base>]  the sections that test what changed since <base> (default: where this branch left master), uncommitted
//!              changes too; tests/sections.txt says which (changed.rs)
//!     --compare  each section named run both ways, the old script (KIT_TEST_STEPS=1) and the Rust one, with the same kit-rs:
//!              their step names (ok: / FAIL:) sorted and compared; exit 0 only when the same
//!     --steps  a passed step said too ("ok: NAME"; the old scripts: KIT_TEST_STEPS=1)
//!     --keep   a Rust section that failed: its folder kept, its path said ("kept: …")
//!     --rs     a section with both a Rust file and an old script: the Rust one (else the old one, until it is taken away)
//! KIT_RS: the kit-rs to test (else the one cargo built with this runner). Run from the repo, rs/ or anywhere below (cargo
//! runs it in rs/); a runner exe on its own (Windows) from the repo's root.
mod changed;
mod ctx;
mod fake;
mod sec {
    include!(concat!(env!("OUT_DIR"), "/e2e_sections.rs"));
}

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Instant;

const LABEL: &str = if cfg!(windows) { "kit.ps1" } else { "kit" };
// the slowest first (measured: tests/run.sh's and tests/run.ps1's lists), so the run is not left waiting on one started last
const SLOW: &str = if cfg!(windows) {
    "task2 task basics plugins dir office review task3 hook list-json mcp tools context push-direct collect only-kit push signed push-auto tell authoring place agents"
} else {
    "task12 task task4 task9 task6 task5 task11 task10 task2 task3 task7 task8 rs-write rs-office rs-gen rs-addrm rs-run dir mcp tools office place context files list-json basics versions push-direct codex-block hook"
};

#[derive(Clone, Copy)]
enum Kind {
    Rust(fn(&mut ctx::Ctx)),
    Old,
}

struct Opt {
    jobs: usize,
    steps: bool,
    rs: bool,
    keep: bool,
}

fn usage() -> ! {
    eprintln!("用法：cargo test --release --test e2e -- [<section>...] [-j N] [--list] [--steps] [--rs] [--keep] [--changed [<base>]] [--compare]");
    std::process::exit(2)
}

fn main() {
    // started as one of a section's fakes (hc, codex, claude: fake.rs), not as the runner
    if let Some(rc) = fake::run() {
        std::process::exit(rc);
    }
    // umask 022 for the Rust sections (tests/lib.sh's for a section with gold), before anything is written: the modes kept in a
    // gold the same wherever it is made or read (home-ci's 0002 gave -rw-rw-r--). The old scripts get the one the runner was
    // started with back (run_old), as under tests/run.sh
    #[cfg(unix)]
    UMASK0.store(unsafe { umask(0o022) } as u32, std::sync::atomic::Ordering::Relaxed);
    let mut opt = Opt { jobs: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4), steps: std::env::var_os("KIT_TEST_STEPS").is_some_and(|v| v == "1"), rs: false, keep: false };
    let (mut sel, mut list, mut changed, mut base, mut compare) = (Vec::<String>::new(), false, false, None::<String>, false);
    let repo = repo();
    let names = sections(&repo, false);
    let mut a = std::env::args().skip(1).peekable();
    while let Some(x) = a.next() {
        match x.as_str() {
            "-j" => opt.jobs = a.next().and_then(|n| n.parse().ok()).filter(|&n| n > 0).unwrap_or_else(|| usage()),
            j if j.starts_with("-j") => opt.jobs = j[2..].parse().ok().filter(|&n| n > 0).unwrap_or_else(|| usage()),
            "--list" => list = true,
            "--steps" => opt.steps = true,
            "--rs" => opt.rs = true,
            "--keep" => opt.keep = true,
            "--compare" => compare = true,
            "--changed" => {
                changed = true;
                if let Some(b) = a.next_if(|b| !b.starts_with('-') && !names.contains_key(b)) {
                    base = Some(b);
                }
            }
            "--bench" | "--nocapture" => {} // (what cargo may hand a test)
            x if x.starts_with('-') => usage(),
            x => sel.push(x.to_string()),
        }
    }
    let kit_rs = std::env::var_os("KIT_RS").filter(|v| !v.is_empty() && v != "off").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_kit-rs")));
    if !kit_rs.is_file() {
        eprintln!("{LABEL}: 找不到 kit-rs（{}；KIT_RS 給一支）", kit_rs.display());
        std::process::exit(2);
    }
    let all = sections(&repo, opt.rs);
    if list && !changed {
        all.keys().for_each(|s| println!("{s}"));
        return;
    }
    for s in &sel {
        if !all.contains_key(s) {
            eprintln!("沒有 {s} 這個 section（--list）");
            std::process::exit(2);
        }
    }
    if compare {
        std::process::exit(compare_all(&repo, &kit_rs, &sel));
    }
    if changed {
        let names: Vec<String> = all.keys().cloned().collect();
        match changed::sections(&repo, base.as_deref(), &names) {
            Ok(c) => {
                for s in c {
                    if !sel.contains(&s) {
                        sel.push(s);
                    }
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        }
        if list {
            sel.iter().for_each(|s| println!("{s}"));
            return;
        }
        if sel.is_empty() {
            println!("{LABEL}: 0 passed, 0 failed");
            return;
        }
    }
    if sel.is_empty() {
        sel = all.keys().cloned().collect();
    }
    // each once, the slowest first
    let mut run: Vec<String> = SLOW.split(' ').filter(|s| sel.iter().any(|x| x == s)).map(String::from).collect();
    for s in sel {
        if !run.contains(&s) {
            run.push(s);
        }
    }
    std::process::exit(if suite(&repo, &kit_rs, &all, &run, &opt) == 0 { 0 } else { 1 });
}

/// the repo's root: the first of the folder now, those above it, and the one cargo built this from, with tests/sections.txt
fn repo() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default();
    here.ancestors().map(Path::to_path_buf).chain([built]).find(|d| d.join("tests/sections.txt").is_file()).unwrap_or_else(|| {
        eprintln!("{LABEL}: 找不到 agentkit 的 tests/sections.txt（在 repo 裡跑）");
        std::process::exit(2)
    })
}

/// every section, by name: the old scripts of this OS (tests/sh/*.sh; Windows tests/ps/*.ps1) and the Rust ones; a name with
/// both: the old one, unless RS
fn sections(repo: &Path, rs: bool) -> BTreeMap<String, Kind> {
    let (d, ext) = if cfg!(windows) { ("tests/ps", ".ps1") } else { ("tests/sh", ".sh") };
    let mut m = BTreeMap::new();
    for e in std::fs::read_dir(repo.join(d)).into_iter().flatten().flatten() {
        if let Some(n) = e.file_name().to_str().and_then(|n| n.strip_suffix(ext)) {
            m.insert(n.to_string(), Kind::Old);
        }
    }
    for (n, f) in sec::ALL {
        if rs || !m.contains_key(*n) {
            m.insert(n.to_string(), Kind::Rust(*f));
        }
    }
    m
}

/// RUN's sections, JOBS at once, said as tests/run.sh says them; the failed count
fn suite(repo: &Path, kit_rs: &Path, all: &BTreeMap<String, Kind>, run: &[String], opt: &Opt) -> u32 {
    let start = Instant::now();
    let o = std::env::temp_dir().join(format!("kit-e2e-run.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("temp folder");
    let keep = keep_dir(repo, kit_rs);
    let kept = run.iter().filter(|s| keep.as_ref().is_some_and(|k| k.join(format!("{s}.rc")).is_file())).count();
    let jobs = opt.jobs.min(run.len().max(1));
    println!("{LABEL}: {} 個 section，同時跑 {}{}", run.len(), opt.jobs, keep.as_ref().map(|_| format!(" 個；同一份程式碼已經過的 {kept} 段沿用")).unwrap_or(" 個".into()));
    let queue = Mutex::new(run.iter().collect::<std::collections::VecDeque<_>>());
    let secs = Mutex::new(BTreeMap::<String, u64>::new());
    std::panic::set_hook(Box::new(|i| PANIC.with(|p| *p.borrow_mut() = i.to_string())));
    std::thread::scope(|sc| {
        for _ in 0..jobs {
            sc.spawn(|| loop {
                let Some(s) = queue.lock().unwrap().pop_front() else { break };
                let t0 = Instant::now();
                let word = if let Some(k) = keep.as_ref().filter(|k| k.join(format!("{s}.rc")).is_file()) {
                    copy_pre(k, &o, s);
                    "ok（沿用）".to_string()
                } else {
                    match all[s] {
                        Kind::Rust(f) => run_rust(s, f, repo, kit_rs, &o, opt),
                        Kind::Old => run_old(s, repo, kit_rs, &o, opt),
                    }
                    let w = match totals(&o, s) {
                        None => "stopped".to_string(),
                        Some((_, f)) if f > 0 => format!("{f} failed"),
                        _ => "ok".to_string(),
                    };
                    if w == "ok" {
                        if let Some(k) = &keep {
                            let _ = std::fs::create_dir_all(k);
                            copy_pre(&o, k, s);
                        }
                    }
                    w
                };
                let t = if word.ends_with("（沿用）") { 0 } else { t0.elapsed().as_secs() };
                secs.lock().unwrap().insert(s.clone(), t);
                println!("  {s:<12} {t:>5}s  {word}");
            });
        }
    });
    let _ = std::panic::take_hook();
    let (mut pass, mut fail) = (0u32, 0u32);
    for s in run {
        let text = std::fs::read(o.join(format!("{s}.out"))).map(|b| String::from_utf8_lossy(&b).replace('\r', "")).unwrap_or_default();
        let tl = format!("{LABEL}: ");
        for l in text.lines() {
            if l.starts_with(&tl) && l.ends_with(" failed") && l.contains(" passed, ") || (cfg!(windows) && l.is_empty()) {
                continue;
            }
            match l.strip_prefix("FAIL: ") {
                Some(r) => println!("FAIL: [{s}] {r}"),
                None => println!("[{s}] {l}"),
            }
        }
        match totals(&o, s) {
            Some((p, f)) => {
                pass += p;
                fail += f;
            }
            None => {
                let rc = std::fs::read_to_string(o.join(format!("{s}.rc"))).ok().and_then(|x| x.split(' ').next().map(String::from)).unwrap_or_default();
                if cfg!(windows) {
                    println!("FAIL: [{s}] the section stopped before its end");
                } else {
                    println!("FAIL: [{s}] the section stopped before its end (exit {rc})");
                }
                fail += 1;
            }
        }
        // the old script itself in a syntax error bash said: what it was to compare did not run as written (tests/run.sh's)
        if matches!(all[s], Kind::Old) && !cfg!(windows) {
            let se = text.lines().filter(|l| l.contains(&format!("sh/{s}.sh: ")) && l.contains("syntax error")).count();
            if se > 0 {
                println!("FAIL: [{s}] tests/sh/{s}.sh itself: bash said syntax error {se} times (its checks did not run as written)");
                fail += 1;
            }
        }
    }
    if !cfg!(windows) {
        let (p, f) = fallbacks(repo, all, run, &o);
        pass += p;
        fail += f;
    }
    let mut top: Vec<(u64, String)> = secs.into_inner().unwrap().into_iter().map(|(s, t)| (t, s)).collect();
    top.sort_by(|a, b| b.cmp(a));
    let top: Vec<String> = top.iter().take(5).map(|(t, s)| format!("{s} {t}s")).collect();
    println!("slowest: {}; all: {}s", top.join(", "), start.elapsed().as_secs());
    println!("{LABEL}: {pass} passed, {fail} failed");
    let _ = std::fs::remove_dir_all(&o);
    fail
}

#[cfg(target_os = "macos")]
type Mode = u16;
#[cfg(all(unix, not(target_os = "macos")))]
type Mode = u32;
#[cfg(unix)]
unsafe extern "C" {
    fn umask(m: Mode) -> Mode;
}
/// the umask the runner was started with (the old scripts': run_old)
#[cfg_attr(not(unix), allow(dead_code))]
static UMASK0: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0o022);

thread_local!(static PANIC: RefCell<String> = const { RefCell::new(String::new()) });

/// a Rust section: its lines and its totals in O/<s>.out, "exit seconds" in O/<s>.rc (an old script's way); a panic (an unwrap,
/// a file not there) a failure of its own: the steps after it did not run
fn run_rust(s: &str, f: fn(&mut ctx::Ctx), repo: &Path, kit_rs: &Path, o: &Path, opt: &Opt) {
    let t0 = Instant::now();
    let text = match ctx::Ctx::new(s, repo, kit_rs, opt.steps) {
        Err(e) => format!("FAIL: section's folder not made: {e}\n"),
        Ok(mut t) => {
            if logs_refusals(s) {
                t.env("KIT_RS_LOG", o.join(format!("{s}.rsfall")));
            }
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut t))).is_err() {
                t.fail_one(&format!("section stopped before its end: {}", PANIC.with(|p| p.borrow().replace('\n', " "))));
            }
            t.gold_end();
            if opt.keep && t.result().1 > 0 {
                t.keep_dir();
                t.say(&format!("kept: {}", t.dir().display()));
            }
            let (p, f, out) = t.result();
            format!("{out}{LABEL}: {p} passed, {f} failed\n")
        }
    };
    let _ = std::fs::write(o.join(format!("{s}.out")), &text);
    let _ = std::fs::write(o.join(format!("{s}.rc")), format!("{} {}\n", if text.ends_with(" 0 failed\n") { 0 } else { 1 }, t0.elapsed().as_secs()));
}

/// an old script as tests/run.sh --one (tests/run.ps1) runs it: its output (2>&1) in O/<s>.out
fn run_old(s: &str, repo: &Path, kit_rs: &Path, o: &Path, opt: &Opt) {
    let t0 = Instant::now();
    let out = std::fs::File::create(o.join(format!("{s}.out"))).expect("out file");
    let mut c;
    if cfg!(windows) {
        let ps = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
        c = Command::new(ps);
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(repo.join("tests/ps").join(format!("{s}.ps1")));
        c.stdout(out).stderr(std::fs::File::create(o.join(format!("{s}.err"))).expect("err file"));
    } else {
        c = Command::new("bash");
        c.arg(repo.join("tests/sh").join(format!("{s}.sh")));
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let m = UMASK0.load(std::sync::atomic::Ordering::Relaxed) as Mode;
            // (umask is async-signal-safe: fine between fork and exec)
            unsafe { c.pre_exec(move || {
                umask(m);
                Ok(())
            }) };
        }
        c.stderr(out.try_clone().expect("out file")).stdout(out);
        // tests/run.sh --one's: kit-rs's check_dirs against bash's, kit-rs as bash's, kit-rs's exit 3 logged
        if matches!(s, "authoring" | "mcp" | "push" | "push-direct" | "collect" | "review") {
            c.env("KIT_RS_CHECK", "1").env("KIT_RS_CHECK_LOG", o.join(format!("{s}.rslog")));
        }
        if matches!(s, "rs" | "rs-write" | "rs-office" | "rs-hooks" | "rs-gen" | "rs-addrm" | "rs-run") {
            c.env("KIT_RS_AS_BASH", "1");
        }
        if logs_refusals(s) {
            c.env("KIT_RS_LOG", o.join(format!("{s}.rsfall")));
        }
    }
    c.env("KIT_RS", kit_rs).stdin(Stdio::null()).current_dir(repo);
    if opt.steps {
        c.env("KIT_TEST_STEPS", "1");
    }
    let rc = c.status().ok().and_then(|x| x.code()).unwrap_or(-1);
    if cfg!(windows) {
        // (run.ps1: its stdout, then its stderr)
        let e = std::fs::read(o.join(format!("{s}.err"))).unwrap_or_default();
        let mut f = std::fs::OpenOptions::new().append(true).open(o.join(format!("{s}.out"))).expect("out file");
        let _ = std::io::Write::write_all(&mut f, &e);
        let _ = std::fs::remove_file(o.join(format!("{s}.err")));
    }
    let _ = std::fs::write(o.join(format!("{s}.rc")), format!("{rc} {}\n", t0.elapsed().as_secs()));
}

/// S's last "kit: N passed, M failed" (Windows: kit.ps1:); none: it stopped
fn totals(o: &Path, s: &str) -> Option<(u32, u32)> {
    let t = std::fs::read(o.join(format!("{s}.out"))).ok()?;
    String::from_utf8_lossy(&t).lines().rev().find_map(|l| {
        let r = l.trim_end_matches('\r').strip_prefix(LABEL)?.strip_prefix(": ")?.strip_suffix(" failed")?;
        let (p, f) = r.split_once(" passed, ")?;
        Some((p.parse().ok()?, f.parse().ok()?))
    })
}

/// FROM/<s>.* copied to TO (a section kept, or taken back)
fn copy_pre(from: &Path, to: &Path, s: &str) {
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let n = e.file_name();
        if n.to_str().is_some_and(|n| n.strip_prefix(s).is_some_and(|x| x.starts_with('.') && !x[1..].contains('.'))) {
            let _ = std::fs::copy(e.path(), to.join(&n));
        }
    }
}

/// KEEP (#314, tests/run.sh's): the sections that passed on this very code (git tree, the kit-rs's bytes, pwsh or not) in the last day, under
/// ~/.cache/kit-tests: not run again. Not with uncommitted changes, nor KIT_TEST_KEEP=off; not on Windows (run.ps1 has none)
fn keep_dir(repo: &Path, kit_rs: &Path) -> Option<PathBuf> {
    if cfg!(windows) || std::env::var_os("KIT_TEST_KEEP").is_some_and(|v| v == "off") {
        return None;
    }
    let git = |a: &[&str]| Command::new("git").arg("-C").arg(repo).args(a).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let tree = git(&["rev-parse", "-q", "--verify", "HEAD^{tree}"])?;
    if !git(&["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return None;
    }
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?.join("kit-tests");
    let _ = std::fs::create_dir_all(&base);
    for e in std::fs::read_dir(&base).into_iter().flatten().flatten() {
        if e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|a| a.as_secs() > 86400) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let ps = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join("pwsh").is_file());
    // (the kit-rs tested in the key too: another build of it is not the one that passed)
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&std::fs::read(kit_rs).ok()?, &mut h);
    Some(base.join(format!("{tree}-rs-{:016x}-{}", std::hash::Hasher::finish(&h), if ps { "ps" } else { "nops" })))
}

/// the sections whose kit-rs logs the inputs it does not take (KIT_RS_LOG, tests/run.sh's), old script or Rust
fn logs_refusals(s: &str) -> bool {
    matches!(s, "rs" | "rs-write" | "rs-office" | "rs-hooks" | "rs-push" | "rs-src" | "rs-sec" | "rs-uni" | "rs-tool" | "rs-col" | "rs-upd" | "rs-gen" | "rs-addrm" | "rs-run" | "mech" | "list-json" | "api")
        || s.strip_prefix("task").is_some_and(|d| d.is_empty() || d.starts_with(|c: char| c.is_ascii_digit()))
}

/// kit-rs's fallbacks to bash (exit 3, KIT_RS_LOG: "code TAB command"), when every section that logs them ran: each code a
/// [code] line of tests/rs-todo.txt, and each [code] line fell back at least once (tests/run.sh's, #291); (passed, failed)
fn fallbacks(repo: &Path, all: &BTreeMap<String, Kind>, run: &[String], o: &Path) -> (u32, u32) {
    let rf = |s: &str| {
        matches!(s, "rs" | "rs-write" | "rs-office" | "rs-push" | "rs-src" | "rs-sec" | "rs-uni" | "rs-tool" | "rs-col" | "rs-upd" | "rs-gen" | "rs-addrm" | "rs-run" | "list-json" | "api")
            || s.strip_prefix("task").is_some_and(|d| d.bytes().all(|c| c.is_ascii_digit()))
    };
    // (macOS: most of them have no gold there)
    if cfg!(target_os = "macos") || run.iter().filter(|s| rf(s)).count() != all.keys().filter(|s| rf(s)).count() {
        return (0, 0);
    }
    let mut n = BTreeMap::<String, u32>::new();
    for s in run {
        for l in std::fs::read_to_string(o.join(format!("{s}.rsfall"))).unwrap_or_default().lines() {
            *n.entry(l.split('\t').next().unwrap_or("").to_string()).or_default() += 1;
        }
    }
    n.remove("");
    let said: Vec<String> = n.iter().map(|(c, k)| format!("{c} {k} 次")).collect();
    println!("kit-rs: 退給 bash 的 {} 種：{}", n.len(), said.join("、"));
    let todo = std::fs::read_to_string(repo.join("tests/rs-todo.txt")).unwrap_or_default();
    let codes: std::collections::BTreeSet<&str> = todo.lines().filter_map(|l| l.strip_prefix('[')?.split_once("] ").map(|(c, _)| c)).filter(|c| c.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).collect();
    let nt: Vec<&str> = n.keys().map(String::as_str).filter(|c| !codes.contains(c)).collect();
    let ng: Vec<&str> = codes.iter().copied().filter(|c| !n.contains_key(*c)).collect();
    if nt.is_empty() && ng.is_empty() {
        return (1, 0);
    }
    let mut w = Vec::new();
    if !nt.is_empty() {
        w.push(format!("not in rs-todo: {}", nt.join(" ")));
    }
    if !ng.is_empty() {
        w.push(format!("in rs-todo, never fell back (done in Rust: take the line out): {}", ng.join(" ")));
    }
    println!("FAIL: [run] kit-rs fallbacks and tests/rs-todo.txt: {}", w.join("; "));
    (0, 1)
}

/// --compare: each of SEL run as the old script and as the Rust section, with the same kit-rs; their steps (ok: NAME, FAIL: NAME)
/// sorted and compared, a name in one only said. 0: the same for all
fn compare_all(repo: &Path, kit_rs: &Path, sel: &[String]) -> i32 {
    let o = std::env::temp_dir().join(format!("kit-e2e-cmp.{}", std::process::id()));
    let opt = Opt { jobs: 1, steps: true, rs: true, keep: false };
    let mut bad = 0;
    std::panic::set_hook(Box::new(|i| PANIC.with(|p| *p.borrow_mut() = i.to_string())));
    for s in sel {
        let Some(f) = sec::ALL.iter().find(|(n, _)| n == s).map(|(_, f)| *f) else {
            println!("compare {s}: no Rust section (rs/tests/e2e/sec/{}.rs)", s.replace('-', "_"));
            bad += 1;
            continue;
        };
        let (old_d, new_d) = (o.join("old"), o.join("rust"));
        let _ = std::fs::create_dir_all(&old_d);
        let _ = std::fs::create_dir_all(&new_d);
        run_old(s, repo, kit_rs, &old_d, &opt);
        run_rust(s, f, repo, kit_rs, &new_d, &opt);
        let steps = |d: &Path| {
            let t = std::fs::read(d.join(format!("{s}.out"))).map(|b| String::from_utf8_lossy(&b).replace('\r', "")).unwrap_or_default();
            let mut v: Vec<String> = t.lines().filter(|l| l.starts_with("ok: ") || l.starts_with("FAIL: ")).map(String::from).collect();
            v.sort();
            (v, totals(d, s))
        };
        let ((a, at), (b, bt)) = (steps(&old_d), steps(&new_d));
        let tot = |t: Option<(u32, u32)>| t.map(|(p, f)| format!("{p} passed, {f} failed")).unwrap_or("stopped".into());
        println!("compare {s}: old {} steps ({}), Rust {} steps ({})", a.len(), tot(at), b.len(), tot(bt));
        let only = |x: &[String], y: &[String]| x.iter().filter(|l| !y.contains(l)).cloned().collect::<Vec<_>>();
        let (oa, ob) = (only(&a, &b), only(&b, &a));
        oa.iter().for_each(|l| println!("  only old:  {l}"));
        ob.iter().for_each(|l| println!("  only Rust: {l}"));
        if oa.is_empty() && ob.is_empty() && at.is_some() && bt.is_some() {
            println!("compare {s}: the same");
        } else {
            bad += 1;
        }
        let _ = std::fs::remove_dir_all(&o);
    }
    let _ = std::panic::take_hook();
    (bad > 0) as i32
}
