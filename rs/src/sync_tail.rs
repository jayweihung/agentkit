//! kit sync's end (cmd_sync's part after apply_claude): kit's commit-msg hook in each channel repo here (commit_hooks_put),
//! the relaunch question taken back when office.conf does not ask, what the sources have that is new told, all of it seen
//! (seen_all, one state.tsv write), and once when a source wants a newer kit (version_nag). Worked out first: a channel
//! list from another machine not kept in the last day (bash asks it there), a name bash splits or globs, a machine.yaml
//! with an error is exit 3 (bash's).
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, records, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

const C: &str = "sync-tail";
const COMMIT_HOOK: &[u8] = br#"#!/bin/sh
# kit: commit-msg (kit sync put it): the commit names a task card (kit task check-commit). The hook that was here before
# kit came, commit-msg.pre-kit, runs first.
if [ -x "$0.pre-kit" ]; then "$0.pre-kit" "$@"; r=$?; if [ $r != 0 ]; then exit $r; fi; fi
if command -v kit >/dev/null 2>&1; then exec kit task check-commit "$1"; fi
if command -v kit.cmd >/dev/null 2>&1; then exec kit.cmd task check-commit "$1"; fi
exit 0"#;

fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
fn git(d: &[u8], a: &[&str]) -> Option<B> {
    let o = Command::new("git").arg("-C").arg(bp(d)).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| chomp(o.stdout))
}

/// commit_repos's names (the words bash's for r in $(...) takes); None: bash's (the list is on another machine, not kept)
fn repo_names(k: &crate::Kit, sh: &crate::sh::Sh) -> R<Vec<B>> {
    let raw: B = if sh.office_get("tasks").is_empty() || !env("KIT_TASKS_HERE").is_empty() {
        let mut o = B::new();
        for (_, v) in crate::office::chan_conf(k) {
            for r in v[0].split(|&c| c == b',') {
                o.extend_from_slice(r);
                o.push(b'\n');
            }
        }
        o
    } else {
        let f = k.conf.join("cache/chan-repos");
        let fresh = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < 1440 * 60);
        if !fresh {
            return Err(C);
        }
        std::fs::read(&f).unwrap_or_default()
    };
    let mut seen: Vec<B> = Vec::new();
    for l in records(&raw) {
        if l.iter().any(|c| !b" \t".contains(c)) && !seen.iter().any(|x| x == l) {
            seen.push(l.to_vec());
        }
    }
    let mut o = Vec::new();
    for l in seen {
        if l.iter().any(|c| b"*?[".contains(c)) {
            return Err(C);
        }
        o.extend(l.split(|c| b" \t".contains(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()));
    }
    Ok(o)
}

fn hooks_put(p: &Paths, names: &[B]) {
    for r in names {
        if !crate::sh::valid_name(r) {
            continue;
        }
        for sub in [&b""[..], b"src/", b"code/", b"git/", b"projects/"] {
            let d = cat(&[&p.home, b"/", sub, r]);
            if !bp(&cat(&[&d, b"/.git"])).exists() {
                continue;
            }
            let hd = match git(&d, &["config", "core.hooksPath"]).filter(|x| !x.is_empty()) {
                Some(h) if h.first() == Some(&b'/') => h,
                Some(h) if h.starts_with(b"~/") => cat(&[&p.home, b"/", &h[2..]]),
                Some(h) => cat(&[&d, b"/", &h]),
                None => {
                    let Some(g) = git(&d, &["rev-parse", "--git-common-dir"]) else { continue };
                    let g = if g.first() == Some(&b'/') { g } else { cat(&[&d, b"/", &g]) };
                    cat(&[&g, b"/hooks"])
                }
            };
            let h = cat(&[&hd, b"/commit-msg"]);
            if std::fs::read(bp(&h)).is_ok_and(|x| crate::sh::lines(&x).any(|l| l.starts_with(b"# kit: commit-msg"))) {
                continue;
            }
            let exists = std::path::Path::new(&bp(&h)).exists();
            if exists && git(&d, &["ls-files", "--error-unmatch", &String::from_utf8_lossy(&h)]).is_some() {
                let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", &d, "：commit-msg 鉤子在 git 裡（".as_bytes(), &h, "），kit 不動它：在裡面加一行 kit task check-commit \"$1\"\n".as_bytes()]));
                continue;
            }
            if std::fs::create_dir_all(bp(&hd)).is_err() {
                continue;
            }
            if exists && std::fs::rename(bp(&h), bp(&cat(&[&h, b".pre-kit"]))).is_err() {
                continue;
            }
            let ok = std::fs::write(bp(&h), cat(&[COMMIT_HOOK, b"\n"])).is_ok() && Command::new("chmod").arg("+x").arg(bp(&h)).stdin(Stdio::null()).status().is_ok_and(|s| s.success());
            if ok {
                say(&cat(&["kit：".as_bytes(), r, " 的 commit 要對到任務卡（commit-msg 鉤子：".as_bytes(), &h, "）".as_bytes()]));
            }
        }
    }
}

/// seen_all : each kind:name's line moved to the end, in this order (state_set one after another; kit init's too)
pub(crate) fn seen_all(st: &State, avail: &[B]) {
    if avail.is_empty() {
        return;
    }
    let d = std::fs::read(&st.0).unwrap_or_default();
    let mut o = B::new();
    for l in crate::sh::lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"seen" && avail.iter().any(|i| *i == f.get(1).copied().unwrap_or(b"")) {
            continue;
        }
        o.extend_from_slice(&cat(&[l, b"\n"]));
    }
    for i in avail {
        o.extend_from_slice(&cat(&[b"seen\t", i, b"\t1\n"]));
    }
    if let Some(dd) = st.0.parent() {
        let _ = std::fs::create_dir_all(dd);
    }
    crate::sync_files::clear_tmp(&st.0, b".rs");
    let t = std::path::PathBuf::from(format!("{}.rs{}", st.0.display(), std::process::id()));
    if std::fs::write(&t, &o).and_then(|_| std::fs::rename(&t, &st.0)).is_ok() {
        crate::sync_files::wrote(); // (else as bash's state_set: left for next time)
    }
}

/// kit-rs sync-tail
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::fallback(c),
    }
}

fn run() -> R<()> {
    let p = Paths::from_env();
    let k = crate::Kit::from_env();
    let sh = crate::sh::Sh::new(k.conf.clone());
    let mut ck = Ck::from_env();
    let st = State::from_conf(&k.conf);
    // worked out before anything is said or written
    let names = repo_names(&k, &sh)?;
    let avail = ck.available()?;
    if avail.iter().any(|i| i.iter().any(|c| b" \t\n*?[".contains(c))) {
        return Err(C);
    }
    let nag = env("QUIET").is_empty() && env("NO_NAG").is_empty();
    let ver = crate::items::kit_version(&ck.lib);
    let need = if nag { ck.wanted_version(&ver)? } else { B::new() };
    if !ck.err.is_empty() {
        return Err(C);
    }
    hooks_put(&p, &names);
    if sh.office_get("relaunch") != b"ask" {
        let _ = std::fs::remove_file(k.conf.join("notes/pending/relaunch"));
    }
    let new: Vec<&B> = avail.iter().filter(|i| st.get(b"seen", i).is_empty()).collect();
    if !new.is_empty() {
        let l: B = new.iter().flat_map(|i| cat(&[b" ", i])).collect();
        say(&cat(&["kit：新：".as_bytes(), &l, "  （要用就 kit add <種類> <名字>）".as_bytes()]));
    }
    seen_all(&st, &avail);
    if nag {
        if need.is_empty() {
            if !st.get(b"nag", b"kit_version").is_empty() {
                st.del(b"nag", b"kit_version");
            }
        } else {
            let v = cat(&[&need, b" ", &ver]);
            if st.get(b"nag", b"kit_version") != v {
                say(&cat(&["kit：團隊要 kit ".as_bytes(), &need, " 以上，你的是 ".as_bytes(), &ver, "。請打  kit self-update".as_bytes()]));
                st.set(b"nag", b"kit_version", Some(&v));
            }
        }
    }
    Ok(())
}
