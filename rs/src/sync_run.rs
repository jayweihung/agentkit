//! kit sync (#291), handed over at the top of unix/kit (kit sync --hook: sync.rs): unix/kit's sync) case and cmd_sync, each
//! part this kit-rs again as unix/kit's rs_sync runs it (addrm.rs Parts): the words, kit's lock, need_init, the sources
//! (sync-fetch; --dry-run: in a copy, dry_sources), --dry-run's list and --expect's hash (sync-plan), each folder with its own
//! (sync-dir, apply_dirs' list), apply_claude, the end (sync-tail), then tell_after. Exit 3: nothing written or said, bash
//! does it all ([sync-odd] in tests/rs-todo.txt); 4: the sources fetched and nothing else, bash does the rest (unix/kit's
//! RS_SYNC: what kit-rs found it would read its own way only then, or a part that stopped). sync --hook-run: the sync kit
//! sync --hook started in the background (sync.rs), its lock taken there: given back at the end (bash's when it is 3 or 4).
use crate::addrm::{die, lock, tell_after, tell_ver, Parts};
use crate::card::B;
use crate::check::{is_url, real_dir, src_name, Ck};
use crate::items::State;
use crate::sync_files::{is_dir, records};
use crate::task_w::fallback;
use std::process::Command;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn p(b: &[u8]) -> std::path::PathBuf {
    crate::sh::p(b)
}
const USAGE: &str = "用法：kit sync [--force] [--dry-run | --expect 雜湊]";

/// what bash reads its own way, read before anything is written or said: an empty source line in MACHINE (src_dir "": cd's
/// own way), a folder whose names bash would split or glob (sync_dirs.rs odd)
fn odd(conf: &[u8], machine: &[u8]) -> bool {
    let mut ck = Ck::from_env();
    if crate::check::is_file(machine) && ck.src_dirs_pub().is_err() {
        return true;
    }
    let st = State::from_conf(&p(conf));
    crate::sync_dirs::dirs_registered(conf).iter().any(|d| crate::sync_dirs::odd(&mut ck, conf, &st, d).is_err())
}

/// kit-rs sync ARGS
pub fn main(raw: &[B]) -> i32 {
    let hook = raw.first().is_some_and(|x| x == b"--hook-run");
    // sync --hook's lock (KIT_LOCKED): given back when kit-rs is stopped or panics (agents.rs hold) or ends but with 3 or 4
    // (bash's then); none: taken here as kit sync takes it
    let held = hook && !env("KIT_LOCKED").is_empty();
    let l = crate::Kit::from_env().conf.join("sync.lock");
    if held {
        crate::agents::hold(&l);
    }
    let c = run(raw, hook, held);
    if held && (cfg!(windows) || (c != 3 && c != 4)) {
        let _ = std::fs::remove_dir(&l); // (sync_hook's trap)
    }
    c
}

fn run(raw: &[B], hook: bool, held: bool) -> i32 {
    // json_mode; --json, --no-tell out (tell_after's)
    let json = raw.iter().any(|x| x == b"--json");
    let no_tell = raw.iter().any(|x| x == b"--no-tell");
    let a: Vec<B> = raw.iter().filter(|x| *x != b"--json" && *x != b"--no-tell").cloned().collect();
    crate::sh::json_out(json);
    #[cfg(unix)]
    if json {
        // json_mode's exec 3>&1: sync-fetch's {"error": …} goes to fd 3 (sync_src.rs die), this one's stdout
        extern "C" {
            fn dup2(a: i32, b: i32) -> i32;
        }
        unsafe { dup2(1, 3) };
    }
    let conf = crate::sh::pb(&crate::Kit::from_env().conf);
    let machine = cat(&[&conf, b"/machine.yaml"]);
    // ---- before anything is written or said
    if (!hook && a.first().is_some_and(|x| x == b"--hook")) || !env("TELL_TIER").is_empty() || odd(&conf, &machine) {
        return fallback("sync-odd"); // (sync --json --hook, tell_send's tiers: bash's)
    }
    let _l = if held { None } else {
        match lock(json) {
            Ok(l) => Some(l),
            Err(c) => return c,
        }
    };
    let before = tell_ver(&conf);
    // ---- the words (unix/kit's sync) case)
    let (mut force, mut dry, mut expect, mut only): (bool, bool, Option<B>, Option<B>) = (false, false, None, None);
    let mut i = if hook { 1 } else { 0 };
    while i < a.len() {
        match a[i].as_slice() {
            b"--force" => force = true,
            b"--only" => {
                if a.get(i + 1).is_none_or(|x| x.is_empty()) || a.len() - i != 2 || dry || expect.is_some() || force {
                    return die(json, "usage", "用法：kit sync --only <種類>:<名字>".as_bytes());
                }
                let x = &a[i + 1];
                let c = x.iter().position(|&c| c == b':');
                let (k, n) = match c { Some(c) => (&x[..c], &x[c + 1..]), None => (&x[..], &x[..]) };
                if !matches!(k, b"rule" | b"skill" | b"mcp" | b"plugin") {
                    return die(json, "usage", "kit sync --only rule|skill|mcp|plugin:<名字>".as_bytes());
                }
                if !crate::check::is_file(&machine) {
                    return die(json, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
                }
                if !matches!(Ck::from_env().find_item(k, n), Ok(Some(_))) {
                    return die(json, "not_found", &cat(&["找不到 ".as_bytes(), x, "（打 kit list 看有哪些）".as_bytes()]));
                }
                only = Some(x.clone());
                break;
            }
            b"--dry-run" => dry = true,
            b"--expect" => {
                match a.get(i + 1).filter(|x| !x.is_empty()) {
                    Some(x) => expect = Some(x.clone()),
                    None => return die(json, "usage", USAGE.as_bytes()),
                }
                i += 1;
            }
            _ => return die(json, "usage", USAGE.as_bytes()),
        }
        i += 1;
    }
    if dry && expect.is_some() {
        return die(json, "usage", "--dry-run 和 --expect 不能一起用".as_bytes());
    }
    // typed: everything to the source's newest (ALL); --only: that one; the background sync: neither (as the caller has them)
    let typed = !hook && only.is_none();
    let parts = Parts {
        json,
        vars: vec![
            ("ALL", if typed { b"1".to_vec() } else { env("ALL") }),
            ("ONLY", only.clone().unwrap_or_else(|| env("ONLY"))),
            ("FORCE", if force { b"1".to_vec() } else { B::new() }),
        ],
    };
    let c = cmd_sync(&parts, &conf, &machine, dry, expect.as_deref(), force);
    if c != 0 {
        return c;
    }
    tell_after(json, !no_tell, b"sync", &conf, &before);
    0
}

/// a folder kit-rs made (dry_sources' copy), taken away when kit-rs ends (bash's on_exit)
struct Gone(B);
impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(p(&self.0));
    }
}

/// cmd_sync [dry] [EXPECT]: 0 done, 1 stopped (said), 3, 4 (bash's)
fn cmd_sync(parts: &Parts, conf: &[u8], machine: &[u8], dry: bool, expect: Option<&[u8]>, force: bool) -> i32 {
    let json = parts.json;
    if !crate::check::is_file(machine) {
        return die(json, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let mut ck = Ck::from_env();
    // M_APPROVALS, M_SIGNERS: the real machine.yaml's, as unix/kit read them when it started
    let (ap, sg) = (ck.yget(machine, b"approvals").join(&b'\n'), ck.yget(machine, b"signers").join(&b'\n'));
    ck.err.clear();
    let (mut src, mut mach) = (ck.src.clone(), machine.to_vec());
    let mut _dry_dir: Option<Gone> = None;
    if dry {
        // dry_sources: the sources brought up to date in a copy, so the clones and machine.yaml stay as they are
        let Some(t) = crate::os::mktemp_d("kit-dry").map(|d| d.into_os_string().into_encoded_bytes()) else { return die(json, "error", "沒辦法開暫存資料夾".as_bytes()) };
        _dry_dir = Some(Gone(t.clone()));
        let _ = std::fs::create_dir_all(p(&cat(&[&t, b"/src"])));
        // (Windows: no cp; kit.ps1's Copy-Item -Recurse)
        let cp = |from: &[u8], to: &[u8], a: &str| if cfg!(windows) { if a == "-p" { std::fs::copy(p(from), p(to)).is_ok() } else { crate::os::cp_r(&p(from), &p(to)) } } else { Command::new("cp").arg(a).arg(p(from)).arg(p(to)).status().is_ok_and(|s| s.success()) };
        for s in ck.yget(machine, b"sources") {
            if !is_url(&s) {
                continue;
            }
            let d = cat(&[&src, b"/", src_name(&s)]);
            let d = real_dir(&d).unwrap_or(d);
            if is_dir(&d) && !cp(&d, &cat(&[&t, b"/src/", src_name(&s)]), "-Rp") {
                return die(json, "error", &cat(&["沒辦法複製來源 ".as_bytes(), src_name(&s)]));
            }
        }
        crate::sync_files::said(&mut ck);
        let ad = crate::sh::join(&src, b".approvals");
        if is_dir(&ad) && !cp(&ad, &cat(&[&t, b"/src/.approvals"]), "-Rp") {
            return die(json, "error", "沒辦法複製核准紀錄".as_bytes());
        }
        if !cp(machine, &cat(&[&t, b"/machine.yaml"]), "-p") {
            return die(json, "error", "沒辦法複製 machine.yaml".as_bytes());
        }
        (src, mach) = (cat(&[&t, b"/src"]), cat(&[&t, b"/machine.yaml"]));
    }
    // ---- the sources (rs_fetch): 3, or kit-rs crashed: bash's (its rs_fetch asks kit-rs again, says why)
    let jo: &[u8] = if json { b"1" } else { b"" };
    // (Windows: its {"error": …} in a file of its own, printed here: no fd 3 there)
    let je = if cfg!(windows) && json { crate::os::mktemp_d("kit-json").map(|d| crate::sh::pb(&d.join("err"))) } else { None };
    let f = parts.run(&[b"sync-fetch"], &[("KIT_INIT", b""), ("JSON_OUT", jo), ("KIT_RS_SRC", &src), ("KIT_RS_MACHINE", &mach), ("KIT_RS_APPROVALS", &ap), ("KIT_RS_SIGNERS", &sg), ("KIT_RS_JSONERR", je.as_deref().unwrap_or(b""))], None, false);
    if let Some(e) = &je {
        if let Ok(d) = std::fs::read(p(e)) {
            crate::sh::put(false, &d);
        }
        let _ = std::fs::remove_dir_all(p(e).parent().unwrap_or(&p(e)));
    }
    match f {
        Ok(_) => {}
        Err(1) => return 1,
        Err(_) => return 3,
    }
    let plan = [("KIT_RS_SRC", &src[..]), ("KIT_RS_MACHINE", &mach[..])];
    // a newer source bash would read its own way (fetched just now): bash does the rest
    if !dry && odd(conf, machine) {
        fallback("sync-odd");
        return 4;
    }
    if dry {
        return match parts.run(&[b"sync-plan"], &plan, None, false) {
            Ok(_) => 0,
            Err(1) => 1,
            Err(_) => 3, // (its copy gone: bash makes its own)
        };
    }
    if let Some(e) = expect {
        let h = match parts.run(&[b"sync-plan", b"--hash"], &plan, None, true) {
            Ok(h) => h,
            Err(1) => return 1,
            Err(_) => return 4, // (plan_hash: bash's, the sources fetched)
        };
        if h.strip_suffix(b"\n").unwrap_or(&h) != e {
            let f = if force { " --force" } else { "" };
            return die(json, "plan-changed", format!("skill 的清單跟 --dry-run 那時候不一樣了（來源更新了，或你改了某個 skill）：什麼都沒改。再打一次  kit sync{f} --dry-run  看新的清單").as_bytes());
        }
    }
    // ---- apply_dirs: each folder with its own; one that is gone (or has no .agentkit any more) leaves the list
    for d in crate::sync_dirs::dirs_registered(conf) {
        if is_dir(&d) {
            match parts.run(&[b"sync-dir", &d], &[], None, false) {
                Ok(_) => {}
                Err(c) => return c,
            }
        }
        let mut ck = Ck::from_env();
        match crate::sync_dirs::dir_items(&mut ck, conf, &d) {
            Ok(v) if v.is_empty() => {
                if let Err(c) = dirs_rm(json, conf, &d) {
                    return c;
                }
            }
            Ok(_) => {}
            Err(c) => {
                fallback(c);
                return 4;
            }
        }
    }
    if let Err(c) = parts.apply_claude() {
        return c;
    }
    match parts.run(&[b"sync-tail"], &[], None, false) {
        Ok(_) => 0,
        Err(c) => c,
    }
}

/// dirs_set DIR rm : DIR off the list of folders kit keeps up to date (the list gone when nothing is left)
fn dirs_rm(json: bool, conf: &[u8], d: &[u8]) -> Result<(), i32> {
    let l = cat(&[conf, b"/dirs"]);
    let _ = std::fs::create_dir_all(p(conf));
    let old = std::fs::read(p(&l)).unwrap_or_default();
    let o: B = records(&old).into_iter().filter(|x| *x != d).flat_map(|x| cat(&[x, b"\n"])).collect();
    if o.is_empty() {
        let _ = std::fs::remove_file(p(&l));
        return Ok(());
    }
    let t = cat(&[&l, format!(".rs{}", std::process::id()).as_bytes()]);
    if std::fs::write(p(&t), &o).is_ok() && std::fs::rename(p(&t), p(&l)).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(p(&t));
    Err(die(json, "error", &cat(&["沒辦法寫 ".as_bytes(), &l])))
}
