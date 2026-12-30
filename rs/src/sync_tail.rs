//! kit sync's end (cmd_sync's part after apply_claude): kit's commit-msg hook in each channel repo here (commit_hooks_put),
//! the relaunch question taken back when office.conf does not ask, what the sources have that is new told, all of it seen
//! (seen_all, one state.tsv write), and once when a source wants a newer kit (version_nag). The words bash splits and globs
//! (for r in $(…)) taken as it takes them, the yaml errors said each time bash reads the file, the channels' repos on
//! another machine asked there (unix/kit channel list --json) as bash asks.
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, records, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

const COMMIT_HOOK: &[u8] = if cfg!(windows) {
    br#"#!/bin/sh
# kit: commit-msg (kit sync put it): the commit names a task card (kit task check-commit). The hook that was here before
# kit came, commit-msg.pre-kit, runs first.
if [ -x "$0.pre-kit" ]; then "$0.pre-kit" "$@"; r=$?; if [ $r != 0 ]; then exit $r; fi; fi
if command -v kit >/dev/null 2>&1; then exec kit task check-commit "$1"; fi
if command -v kit.cmd >/dev/null 2>&1; then exec kit.cmd task check-commit "$1"; fi
exit 0"#
} else {
    r#"#!/bin/sh
# kit: commit-msg (kit sync put it): the commit names a task card (kit task check-commit). The hook that was here before
# kit came, commit-msg.pre-kit, runs first. A kit that cannot run (not there, broken): a check of the flow, not a gate, so
# the commit is let through and kept in unchecked-commits.tsv, for kit task stopcheck to check once kit is back.
if [ -x "$0.pre-kit" ]; then "$0.pre-kit" "$@"; r=$?; if [ $r != 0 ]; then exit $r; fi; fi
k=kit; command -v kit >/dev/null 2>&1 || k=$HOME/.local/bin/kit
"$k" task check-commit "$1" && exit 0
r=$?; [ $r -gt 2 ] || exit $r
c=${AGENTKIT_CONFIG:-$HOME/.config/agentkit}; mkdir -p "$c" 2>/dev/null
printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%s)" "$(git rev-parse --show-toplevel 2>/dev/null || pwd)" "$(sed -n '/^[^#]/{p;q;}' "$1" 2>/dev/null | tr '\t' ' ')" "kit 不能用（結束碼 ${r}）" "${KIT_TAB:-${HC_TERMINAL_ID:-$(id -un 2>/dev/null)}}" >> "$c/unchecked-commits.tsv" 2>/dev/null
echo "kit: kit 不能用（結束碼 ${r}）：這次沒檢查任務，commit 放行；到 kit 的 clone 跑 sh unix/install.sh 裝回來" >&2
exit 0"#
        .as_bytes()
};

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
            chan_repos_ask(&f);
        }
        crate::nf::read(&f).unwrap_or_default()
    };
    let mut seen: Vec<B> = Vec::new();
    for l in records(&raw) {
        if l.iter().any(|c| !b" \t".contains(c)) && !seen.iter().any(|x| x == l) {
            seen.push(l.to_vec());
        }
    }
    Ok(crate::check::bash_words(&seen.join(&b'\n')))
}

/// "$0" channel list --json | grep -o '"repos": \[[^]]*\]' | sed … | grep -o '"[^"]*"' | tr -d '"' > F.$$ && mv -f F.$$ F
fn chan_repos_ask(f: &std::path::Path) {
    if let Some(d) = f.parent() {
        let _ = crate::nf::create_dir_all(d);
    }
    // (Windows: this kit-rs, whose kit channel list it is there)
    let sh = crate::hooks::kit_exe().into_encoded_bytes();
    let out = if sh.is_empty() { B::new() } else {
        Command::new(bp(&sh)).args(["channel", "list", "--json"]).env("KIT_RS_LF", "1").stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default()
    };
    let mut o = B::new();
    for l in crate::sh::lines(&out) {
        let mut i = 0;
        while let Some(p) = l[i..].windows(10).position(|w| w == b"\"repos\": [") {
            let a = i + p + 10;
            let Some(e) = l[a..].iter().position(|&c| c == b']') else { break };
            let m = &l[a..a + e];
            let mut j = 0;
            while let Some(q) = m[j..].iter().position(|&c| c == b'"') {
                let s0 = j + q + 1;
                let Some(r) = m[s0..].iter().position(|&c| c == b'"') else { break };
                o.extend_from_slice(&cat(&[&m[s0..s0 + r], b"\n"]));
                j = s0 + r + 1;
            }
            i = a + e + 1;
        }
    }
    let t = std::path::PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
    if crate::nf::write(&t, &o).is_ok() {
        let _ = crate::nf::rename(&t, f);
    }
}

fn hooks_put(p: &Paths, names: &[B]) {
    for r in names {
        if !crate::sh::valid_name(r) {
            continue;
        }
        let j = crate::sh::join;
        for sub in [&b""[..], b"src", b"code", b"git", b"projects"] {
            let d = if sub.is_empty() { j(&p.home, r) } else { j(&j(&p.home, sub), r) };
            if !bp(&j(&d, b".git")).exists() {
                continue;
            }
            let rooted = crate::sh::rooted;
            let hd = match git(&d, &["config", "core.hooksPath"]).map(|x| if cfg!(windows) { x.trim_ascii().to_vec() } else { x }).filter(|x| !x.is_empty()) {
                Some(h) if h.starts_with(b"~/") => j(&p.home, &h[2..]),
                Some(h) if rooted(&h) => h,
                Some(h) => j(&d, &h),
                None => {
                    let Some(g) = git(&d, &["rev-parse", "--git-common-dir"]).map(|x| if cfg!(windows) { x.trim_ascii().to_vec() } else { x }) else { continue };
                    let g = if rooted(&g) { g } else { j(&d, &g) };
                    j(&g, b"hooks")
                }
            };
            let h = j(&hd, b"commit-msg");
            let now = crate::nf::read(bp(&h)).ok();
            // kit's own already: an older kit's put over (the one before kit stays in .pre-kit), quietly
            let ours = now.as_ref().is_some_and(|x| crate::sh::lines(x).any(|l| l.starts_with(b"# kit: commit-msg")));
            if ours && (cfg!(windows) || now.as_ref().is_some_and(|x| x.as_slice() == cat(&[COMMIT_HOOK, b"\n"]).as_slice())) {
                continue;
            }
            let exists = std::path::Path::new(&bp(&h)).exists();
            if exists && git(&d, &["ls-files", "--error-unmatch", &String::from_utf8_lossy(&h)]).is_some() {
                let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", &d, "：commit-msg 鉤子在 git 裡（".as_bytes(), &h, "），kit 不動它：在裡面加一行 kit task check-commit \"$1\"\n".as_bytes()]));
                continue;
            }
            if crate::nf::create_dir_all(bp(&hd)).is_err() {
                continue;
            }
            if exists && !ours && crate::nf::rename(bp(&h), bp(&cat(&[&h, b".pre-kit"]))).is_err() {
                continue;
            }
            let ok = crate::nf::write(bp(&h), cat(&[COMMIT_HOOK, b"\n"])).is_ok() && (cfg!(windows) || Command::new("chmod").arg("+x").arg(bp(&h)).stdin(Stdio::null()).status().is_ok_and(|s| s.success()));
            if ok && !ours {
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
    if cfg!(windows) {
        // (kit.ps1's Seen-All: only the ones not seen yet, each added at the end)
        for i in avail {
            if !crate::sh::lines(&crate::nf::read(&st.0).unwrap_or_default()).any(|l| l.split(|&c| c == b'\t').take(2).eq([&b"seen"[..], i].into_iter())) {
                st.set(b"seen", i, Some(b"1"));
            }
        }
        return;
    }
    let d = crate::nf::read(&st.0).unwrap_or_default();
    let mut o = B::new();
    for l in crate::sh::lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"seen" && avail.iter().any(|i| *i == f.get(1).copied().unwrap_or(b"")) {
            continue;
        }
        o.extend_from_slice(&cat(&[l, b"\n"]));
    }
    for (j, i) in avail.iter().enumerate() {
        if !avail[j + 1..].contains(i) {
            o.extend_from_slice(&cat(&[b"seen\t", i, b"\t1\n"])); // (one said twice: where its last state_set put it)
        }
    }
    if let Some(dd) = st.0.parent() {
        let _ = crate::nf::create_dir_all(dd);
    }
    crate::sync_files::clear_tmp(&st.0, b".rs");
    let t = std::path::PathBuf::from(format!("{}.rs{}", st.0.display(), std::process::id()));
    if crate::nf::write(&t, &o).and_then(|_| crate::nf::rename(&t, &st.0)).is_ok() {
        crate::sync_files::wrote(); // (else as bash's state_set: left for next time)
    }
}

/// kit-rs sync-tail
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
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
    // for i in $(available): its words; machine.yaml's errors said at each of bash's reads (available twice, then version_nag's)
    let avail = crate::check::bash_words(&ck.available()?.join(&b'\n'));
    let e1 = std::mem::take(&mut ck.err);
    let nag = env("QUIET").is_empty() && env("NO_NAG").is_empty();
    let ver = crate::items::kit_version(&ck.lib);
    let need = if nag { ck.wanted_version(&ver)? } else { B::new() };
    let e2 = std::mem::take(&mut ck.err);
    let warn = |e: &[u8]| {
        if !e.is_empty() {
            let mut o = std::io::stderr().lock();
            let _ = o.write_all(e).and_then(|_| o.flush());
        }
    };
    hooks_put(&p, &names);
    if sh.office_get("relaunch") != b"ask" {
        let _ = crate::nf::remove_file(k.conf.join("notes/pending/relaunch"));
    }
    warn(&e1);
    let new: Vec<&B> = avail.iter().filter(|i| st.get(b"seen", i).is_empty()).collect();
    if !new.is_empty() {
        let l: B = new.iter().flat_map(|i| cat(&[b" ", i])).collect();
        say(&cat(&["kit：新：".as_bytes(), &l, "  （要用就 kit add <種類> <名字>）".as_bytes()]));
    }
    seen_all(&st, &avail);
    warn(&e1);
    if nag {
        warn(&e2);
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
