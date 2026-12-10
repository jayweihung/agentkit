//! kit sync --dry-run's list of what it would do with skills, and --expect's hash of it (unix/kit's plan_all, sync_dry_run,
//! plan_hash; #291): the account's skills for Claude and, with Codex or omp, ~/.agents/skills, from sync_skills.rs's plan.
//! For unix/kit's cmd_sync through rs_sync: KIT_RS_SRC, KIT_RS_MACHINE (--dry-run: its copies). Exit 3 before anything is
//! said: a folder with its own (dir_items: the placed agents', bash's), a name bash would split or glob, a machine.yaml with
//! an error (tests/rs-todo.txt [sync-plan]).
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
    if let Some(r) = p.strip_prefix(&cat(&[here, b"/"])[..]) {
        return r.to_vec();
    }
    if let Some(r) = p.strip_prefix(&cat(&[home, b"/"])[..]) {
        return cat(&[b"~/", r]);
    }
    p.to_vec()
}

/// kit-rs sync-plan [--hash]: kit sync --dry-run's words, or (--hash) plan_hash's number
pub fn main(a: &[B]) -> i32 {
    let odd = || crate::task_w::fallback("sync-plan");
    let hash = match a {
        [] => false,
        [x] if x == b"--hash" => true,
        _ => return odd(),
    };
    let (machine, src) = (env("KIT_RS_MACHINE"), env("KIT_RS_SRC"));
    if machine.is_empty() || src.is_empty() {
        return odd();
    }
    let k = crate::Kit::from_env();
    let p = crate::sync_files::Paths::from_env();
    if std::fs::read(k.conf.join("dirs")).unwrap_or_default().split(|&c| c == b'\n').any(|l| l.iter().any(|&c| c != b' ' && c != b'\t')) {
        return odd();
    }
    let mut ck = Ck::from_env();
    ck.machine = bp(&machine);
    ck.src = src;
    let st = State::from_conf(&k.conf);
    let Ok(w) = ck.wanted() else { return odd() };
    if !ck.err.is_empty() {
        return odd();
    }
    let lines: Vec<B> = w.iter().filter_map(|x| x.strip_prefix(b"skill:").map(|n| n.to_vec())).collect();
    let names: Vec<B> = lines.iter().filter(|x| !x.is_empty()).cloned().collect();
    let plain = |n: &B| !n.is_empty() && n[0] != b'-' && !n.iter().any(|c| b" \t\n*?[".contains(c));
    let mut targets: Vec<(B, &[u8])> = vec![(cat(&[&p.claude_dir, b"/skills"]), b"skill")];
    if p.has_codex() || p.has_omp() {
        targets.push((cat(&[&p.home, b"/.agents/skills"]), b"skill.agents"));
    }
    let mut rows: Vec<(B, &'static str, B, B)> = Vec::new();
    for (dir, kind) in &targets {
        if !names.iter().all(plain) || !st.list(kind).iter().all(plain) {
            return odd();
        }
        let Ok(r) = crate::sync_skills::plan(&mut ck, &st, dir, kind, &names, &lines) else { return odd() };
        rows.extend(r.into_iter().map(|(a, n, s, _)| (dir.clone(), a, n, s)));
    }
    if !ck.err.is_empty() {
        return odd();
    }
    let text: B = rows.iter().map(|(d, a, n, s)| cat(&[d, b"\t", a.as_bytes(), b"\t", n, b"\t", s])).collect::<Vec<B>>().join(&b'\n');
    let h = crate::list::cksum(&cat(&[&text, b"\n"])).0.to_string();
    let mut o = B::new();
    if hash {
        o = format!("{h}\n").into_bytes();
    } else if env("QUIET").is_empty() {
        let force = if env("FORCE").is_empty() { "" } else { " --force" };
        o.extend_from_slice(format!("kit sync{force} 會這樣改 skill（只看 skill；rule、MCP 等照常更新）：\n").as_bytes());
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
                    // (typed kit sync: only the held ones the source has a newer one of)
                    let Ok(f) = ck.find_item(b"skill", n) else { return odd() };
                    let f = f.unwrap_or_default();
                    let dn = match f.iter().rposition(|&c| c == b'/') { Some(0) => b"/".to_vec(), Some(i) => f[..i].to_vec(), None => b".".to_vec() };
                    if crate::sync_skills::dir_hash(&bp(&dn)) == *s {
                        continue;
                    }
                    "固定在這一版（kit hold）：不換"
                }
                _ => continue,
            };
            o.extend_from_slice(&cat(&[b"  ", &here_short(&here, d, &home), b"/", n, "：".as_bytes(), what.as_bytes(), b"\n"]));
            shown = true;
        }
        if !shown {
            o.extend_from_slice("  （沒有要改的）\n".as_bytes());
        }
        o.extend_from_slice(format!("清單的雜湊：{h}。要照這份做：kit sync{force} --expect {h}（到時候清單變了就什麼都不改）\n").as_bytes());
    }
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(&o).and_then(|_| so.flush());
    0
}
