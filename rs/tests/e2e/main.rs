//! kit's end-to-end tests, in sections (the names tests/sections.txt uses), each rs/tests/e2e/sec/<name>.rs (its pub fn
//! run(&mut Ctx); build.rs lists them: adding one is adding its file). CI runs it (cargo test, or the built e2e.exe on Windows). Its
//! output is what CI reads: a line a section as it ends, each section's lines with [name] in front (FAIL: [name] ...), the
//! slowest, and last "kit: N passed, M failed" ("kit.ps1: ..." on Windows).
//!   cargo test --release --test e2e -- [<section>...] [-j N] [--list] [--steps] [--keep] [--changed [<base>]]
//!     -j N     N sections at once (the default: one per core)
//!     --list   the sections, a line each, nothing run (with --changed: those it picks, why on stderr)
//!     --changed [<base>]  the sections that test what changed since <base> (default: where this branch left master), uncommitted
//!              changes too; tests/sections.txt says which (changed.rs)
//!     --steps  a passed step said too ("ok: NAME")
//! KIT_TEST_ITEMS=1: each check a line "ITEM<tab>[section] NAME<tab><tab>過|沒過<tab>ok|fail" (#598, app-ci's test items)
//!     --keep   a section that failed: its folder kept, its path said ("kept: …")
//!     --rs     taken and ignored (every section is the Rust one; the old scripts, tests/sh and tests/ps, are gone)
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
// the slowest first (measured), so the run is not left waiting on one started last
const SLOW: &str = if cfg!(windows) {
    "plugins win-install task2 task basics dir office review task3 hook list-json mcp tools context push-direct collect only-kit push signed push-auto tell authoring place agents"
} else {
    "relaunch swap-go swap-role swap task12 task task4 task9 task6 task5 task11 task10 task2 task3 task7 task8 rs-write rs-office rs-gen rs-addrm rs-run dir mcp tools office place context files list-json basics versions push-direct codex-block hook"
};

type Sec = fn(&mut ctx::Ctx);

struct Opt {
    jobs: usize,
    steps: bool,
    keep: bool,
}

fn usage() -> ! {
    eprintln!("用法：cargo test --release --test e2e -- [<section>...] [-j N] [--list] [--steps] [--keep] [--changed [<base>]]");
    std::process::exit(2)
}

fn main() {
    // started as one of a section's fakes (hc, codex, claude: fake.rs), not as the runner
    if let Some(rc) = fake::run() {
        std::process::exit(rc);
    }
    // umask 022 before anything is written: the modes kept in a gold the same wherever it is made or read (home-ci's 0002 gave
    // -rw-rw-r--)
    #[cfg(unix)]
    unsafe {
        umask(0o022);
    }
    let mut opt = Opt { jobs: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4), steps: std::env::var_os("KIT_TEST_STEPS").is_some_and(|v| v == "1"), keep: false };
    let (mut sel, mut list, mut changed, mut base) = (Vec::<String>::new(), false, false, None::<String>);
    let repo = repo();
    let all = sections();
    let mut a = std::env::args().skip(1).peekable();
    while let Some(x) = a.next() {
        match x.as_str() {
            "-j" => opt.jobs = a.next().and_then(|n| n.parse().ok()).filter(|&n| n > 0).unwrap_or_else(|| usage()),
            j if j.starts_with("-j") => opt.jobs = j[2..].parse().ok().filter(|&n| n > 0).unwrap_or_else(|| usage()),
            "--list" => list = true,
            "--steps" => opt.steps = true,
            "--rs" => {} // (tests/run.sh and run.ps1 of before handed it over)
            "--keep" => opt.keep = true,
            "--changed" => {
                changed = true;
                if let Some(b) = a.next_if(|b| !b.starts_with('-') && !all.contains_key(b)) {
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
    // win-build (#371): 3+ sections by hand go through win-manual.ps1, which pauses them while CI runs
    if cfg!(windows) && sel.len() >= 3 && std::env::var_os("HERDR_CI_JOB").is_none() && Path::new("C:/Users/build/bin/ci-job.ps1").is_file() {
        let me = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "e2e.exe".into());
        let args: Vec<String> = std::env::args().skip(1).collect();
        // (cd first: the runner finds tests/sections.txt from the folder it runs in, and win-manual.ps1 runs it there)
        eprintln!("{LABEL}: 這台的 CI 也在跑，手動跑 3 段以上請改用：\n  cd '{}'; powershell -NoProfile -ExecutionPolicy Bypass -File C:/Users/build/bin/win-manual.ps1 -Name e2e {me} {}", repo.display(), args.join(" "));
        std::process::exit(2);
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

/// every section, by name
fn sections() -> BTreeMap<String, Sec> {
    sec::ALL.iter().map(|(n, f)| (n.to_string(), *f)).collect()
}

/// RUN's sections, JOBS at once, said as tests/run.sh says them; the failed count
fn suite(repo: &Path, kit_rs: &Path, all: &BTreeMap<String, Sec>, run: &[String], opt: &Opt) -> u32 {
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
                    run_rust(s, all[s], repo, kit_rs, &o, opt);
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
    let items = std::env::var_os("KIT_TEST_ITEMS").is_some_and(|v| v == "1");
    // Windows: an antivirus that takes this build's kit-rs.exe fails whatever runs it (ERROR_VIRUS_INFECTED): said first, so
    // CI's notice, which names the first failed ones, says why and not only which
    if run.iter().any(|s| std::fs::read(o.join(format!("{s}.out"))).is_ok_and(|b| String::from_utf8_lossy(&b).contains("(os error 225)"))) {
        println!("FAIL: 防毒軟體（Windows Defender）擋了這個 commit 的 kit-rs.exe（os error 225），下面沒過的多半是這個原因，不是程式改壞");
    }
    for s in run {
        let text = std::fs::read(o.join(format!("{s}.out"))).map(|b| String::from_utf8_lossy(&b).replace('\r', "")).unwrap_or_default();
        let tl = format!("{LABEL}: ");
        for l in text.lines() {
            if l.starts_with(&tl) && l.ends_with(" failed") && l.contains(" passed, ") || (cfg!(windows) && l.is_empty()) {
                continue;
            }
            if let Some(r) = l.strip_prefix("ITEM\t") {
                if items {
                    println!("ITEM\t[{s}] {r}");
                }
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
thread_local!(static PANIC: RefCell<String> = const { RefCell::new(String::new()) });

/// a section: its lines and its totals in O/<s>.out, "exit seconds" in O/<s>.rc; a panic (an unwrap,
/// a file not there) a failure of its own: the steps after it did not run
fn run_rust(s: &str, f: Sec, repo: &Path, kit_rs: &Path, o: &Path, opt: &Opt) {
    let t0 = Instant::now();
    let text = match ctx::Ctx::new(s, repo, kit_rs, opt.steps) {
        Err(e) => format!("FAIL: section's folder not made: {e}\n"),
        Ok(mut t) => {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut t))).is_err() {
                t.fail_one(&format!("section stopped before its end: {}", PANIC.with(|p| p.borrow().replace('\n', " "))));
            }
            t.gold_end();
            // #431: most reds of a section with saved outputs are a change on purpose its gold was not brought along with
            if t.result().1 > 0 && repo.join("tests/gold").join(s).is_dir() && std::env::var_os("KIT_GOLD").is_none() {
                t.say(&format!("hint: {s} checks against tests/gold/{s}/: if the output changed on purpose, KIT_GOLD=update runs it again and keeps what it gives (see the diff before committing)"));
            }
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
/// ~/.cache/kit-tests: not run again. Not with uncommitted changes, nor KIT_TEST_KEEP=off; not on Windows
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
