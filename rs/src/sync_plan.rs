//! kit sync --dry-run's list of what it would do with skills, and --expect's hash of it (unix/kit's plan_all, sync_dry_run,
//! plan_hash; #291): the account's skills for Claude and, with Codex or omp, ~/.agents/skills, from sync_skills.rs's plan.
//! For unix/kit's cmd_sync through rs_sync: KIT_RS_SRC, KIT_RS_MACHINE (--dry-run: its copies). As bash: the folders with
//! their own first (dir_items), the names as its for takes them (split, globbed), the yaml errors said where bash reads.
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use std::io::Write;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(n: &str) -> B {
    std::env::var_os(n).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn bp(b: &[u8]) -> std::path::PathBuf {
    std::path::PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
/// here_short DIR PATH: inside DIR relative to it, else with ~ for the home folder
fn here_short(here: &[u8], p: &[u8], home: &[u8]) -> B {
    let sep: &[u8] = if cfg!(windows) { b"\\" } else { b"/" }; // (Windows: kit.ps1's Here-Short, its \\)
    if let Some(r) = p.strip_prefix(&cat(&[here, sep])[..]) {
        return r.to_vec();
    }
    if let Some(r) = p.strip_prefix(&cat(&[home, sep])[..]) {
        return cat(&[b"~", sep, r]);
    }
    p.to_vec()
}

/// kit-rs sync-plan [--hash]: kit sync --dry-run's words, or (--hash) plan_hash's number
pub fn main(a: &[B]) -> i32 {
    let odd = crate::task_w::refuse_code;
    let hash = match a {
        [] => false,
        [x] if x == b"--hash" => true,
        _ => crate::sync_files::bad_call("sync-plan"),
    };
    let k = crate::Kit::from_env();
    let p = crate::sync_files::Paths::from_env();
    let conf = crate::sh::pb(&k.conf);
    let mut ck = Ck::from_env();
    // (unix/kit's MACHINE and KIT_SRC; none given: kit-rs's own)
    let (machine, src) = (env("KIT_RS_MACHINE"), env("KIT_RS_SRC"));
    if !machine.is_empty() {
        ck.machine = bp(&machine);
    }
    if !src.is_empty() {
        ck.src = src;
    }
    let st = State::from_conf(&k.conf);
    let said = |ck: &mut Ck| {
        if !ck.err.is_empty() {
            let _ = std::io::stderr().lock().write_all(&std::mem::take(&mut ck.err));
        }
    };
    // plan_in DIR KIND <<< SKILLS : skills_plan's rows with DIR in front
    let mut rows: Vec<(B, &'static str, B, B)> = Vec::new();
    let mut plan_in = |ck: &mut Ck, dir: &[u8], kind: &[u8], skills: &[u8]| -> Result<(), &'static str> {
        let lines: Vec<B> = skills.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
        let names = crate::check::bash_words(skills);
        let r = crate::sync_skills::plan(ck, &st, dir, kind, &names, &lines)?;
        rows.extend(r.into_iter().map(|(a, n, s, _)| (dir.to_vec(), a, n, s)));
        Ok(())
    };
    let skills_of = |v: &[B]| -> B { v.iter().filter_map(|x| x.strip_prefix(b"skill:")).collect::<Vec<_>>().join(&b'\n') };
    // the folders' own first, as kit sync does
    for d in crate::sync_codex::dirs_registered(&conf) {
        if !crate::sync_files::is_dir(&d) {
            continue;
        }
        let items = match crate::sync_dirs::dir_items(&mut ck, &conf, &d) {
            Ok(v) => v,
            Err(c) => return odd(c),
        };
        said(&mut ck);
        let sk = skills_of(&items);
        if let Err(c) = plan_in(&mut ck, &crate::sh::join(&d, b".claude/skills"), &cat(&[b"dir:", &d, b":skill"]), &sk) {
            return odd(c);
        }
        let kd = cat(&[b"dir:", &d, b":skill.agents"]);
        if p.has_codex() || p.has_omp() || !st.list(&kd).is_empty() {
            if let Err(c) = plan_in(&mut ck, &crate::sh::join(&d, b".agents/skills"), &kd, &sk) {
                return odd(c);
            }
        }
    }
    let w = match ck.wanted() {
        Ok(v) => v,
        Err(c) => return odd(c),
    };
    said(&mut ck);
    let sk = skills_of(&w);
    if let Err(c) = plan_in(&mut ck, &crate::sh::join(&p.claude_dir, b"skills"), b"skill", &sk) {
        return odd(c);
    }
    if p.has_codex() || p.has_omp() {
        if let Err(c) = plan_in(&mut ck, &crate::sh::join(&p.home, b".agents/skills"), b"skill.agents", &sk) {
            return odd(c);
        }
    }
    let text: B = rows.iter().map(|(d, a, n, s)| cat(&[d, b"\t", a.as_bytes(), b"\t", n, b"\t", s])).collect::<Vec<B>>().join(&b'\n');
    // (Windows: kit.ps1's Plan-Hash, the first 4 bytes of the SHA-256 as a UInt32 (little end first); each kit checks its own)
    let h = if cfg!(windows) { let s = crate::sha::sha256(&cat(&[&text, b"\n"])); u32::from_le_bytes([s[0], s[1], s[2], s[3]]).to_string() } else { crate::list::cksum(&cat(&[&text, b"\n"])).0.to_string() };
    let put = |b: &[u8]| {
        let mut so = std::io::stdout().lock();
        let _ = so.write_all(b).and_then(|_| so.flush());
    };
    if hash {
        put(format!("{h}\n").as_bytes());
        return 0;
    }
    // (say: nothing with QUIET; the held rows' find_item still runs, its errors said)
    let quiet = !env("QUIET").is_empty();
    let put = |b: &[u8]| {
        if !quiet {
            put(b);
        }
    };
    let force = if env("FORCE").is_empty() { "" } else { " --force" };
    put(format!("kit sync{force} 會這樣改 skill（只看 skill；rule、MCP 等照常更新）：\n").as_bytes());
    let (here, home) = (crate::sh::pwd(), env("HOME"));
    let mut shown = false;
    for (d, a, n, s) in &rows {
        let what = match *a {
            "add" => "新增",
            "update" => "更新",
            "replace" => "你改過的先備份，再換新的",
            "remove" => "拿掉",
            "drop" => "你改過的先備份，再拿掉",
            "keep" => "不再要了，但你改過：留著，之後歸你",
            "modified" => "你改過：跳過（--force 會先備份再換）",
            "foreign" => "不是 kit 放的（git 有記錄）：跳過",
            "missing" => "來源裡找不到：跳過",
            "takeover" => "不是 kit 放的：先備份，再換成 kit 的",
            "held" => {
                // (typed kit sync: only the held ones the source has a newer one of; find_item's errors said)
                let f = match ck.find_item(b"skill", n) {
                    Ok(f) => f,
                    Err(c) => return odd(c),
                };
                said(&mut ck);
                let f = f.unwrap_or_default();
                let dn = match f.iter().rposition(|&c| c == b'/' || (cfg!(windows) && c == b'\\')) { Some(0) => b"/".to_vec(), Some(i) => f[..i].to_vec(), None => b".".to_vec() };
                if crate::sync_skills::dir_hash(&bp(&dn)) == *s {
                    continue;
                }
                "固定在這一版（kit hold）：不換"
            }
            _ => continue,
        };
        put(&cat(&[b"  ", &here_short(&here, d, &home), b"/", n, "：".as_bytes(), what.as_bytes(), b"\n"]));
        shown = true;
    }
    if !shown {
        put("  （沒有要改的）\n".as_bytes());
    }
    put(format!("清單的雜湊：{h}。要照這份做：kit sync{force} --expect {h}（到時候清單變了就什麼都不改）\n").as_bytes());
    0
}
