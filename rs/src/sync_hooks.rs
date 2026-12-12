//! kit sync's hooks for Codex and omp (apply_claude's part, unix/kit's codex_hooks, omp_hook, omp_compact): kit's three
//! entries in ~/.codex/hooks.json (one json_edit, state.tsv after), whether Codex trusts them (codex_own_trust: Codex's
//! app-server asked, else a question once), the team's deny rules kept for kit codex-guard (ctx/required-deny.txt), omp's
//! hook module (templates/omp-hook.txt) and the team's compact in omp's config (omp config set / reset). As bash: the yaml
//! errors of machine.yaml, the sources' kit.yaml and omp's config.yml said where bash reads them, no template: kit's kit.js
//! taken out, an edit json.awk refuses: its words, kit stops (5).
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::{hook_json, kit_path, Edit};
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

pub(crate) const OMP_HOOK_HEAD: &[u8] = b"// kit's omp hook: written by kit (agentkit); edits here are overwritten.";

fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
/// hook_cmd [ARGS]
pub(crate) fn hook_cmd(lib: &std::path::Path, a: &[u8]) -> B {
    if cfg!(windows) {
        return crate::claude::ps_hook_cmd(a);
    }
    cat(&[b"'", &kit_path(lib), b"' ", a])
}
/// Codex's hook entry (Hook-Json, not Claude's: Windows' kit.ps1 through PowerShell)
fn codex_json(lib: &std::path::Path, a: &[u8], t: &[u8]) -> B {
    if !cfg!(windows) {
        return hook_json(lib, a, t);
    }
    cat(&[b"{\"hooks\":[{\"type\":\"command\",\"command\":", &crate::claude::json_str(&hook_cmd(lib, a)), b",\"timeout\":", t, b"}]}"])
}
/// json_arr : lines (not empty ones) -> ["a", "b"]
fn json_arr(v: &[B]) -> B {
    let x: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| crate::sh::json_s(x)).collect();
    cat(&[b"[", &x.join(&b", "[..]), b"]"])
}
/// omp_hook_js SYNC ONLY DENY [HANDOFF [SEND]] : the module, its last new line off; None: no template
pub(crate) fn omp_hook_js(lib: &std::path::Path, sync: &[u8], only: &[B], deny: &[B], handoff: &[u8], send: &[u8]) -> Option<B> {
    let t = [lib.join("templates/omp-hook.txt"), lib.join("../templates/omp-hook.txt")].into_iter().find(|f| f.is_file())?;
    let d = std::fs::read(t).ok()?;
    let js = |x: &[u8]| if x.is_empty() { b"null".to_vec() } else { crate::sh::json_s(x) };
    let subs: [(&[u8], B); 5] = [(b"__SYNC__", js(sync)), (b"__HANDOFF__", js(handoff)), (b"__SEND__", js(send)), (b"__ONLY__", json_arr(only)), (b"__DENY__", json_arr(deny))];
    let mut o = B::new();
    for l in crate::sync_files::records(&d) {
        let mut l = l.to_vec();
        for (k, v) in &subs {
            let mut r = B::new();
            let mut i = 0;
            while i < l.len() {
                if l[i..].starts_with(k) {
                    r.extend_from_slice(v);
                    i += k.len();
                } else {
                    r.push(l[i]);
                    i += 1;
                }
            }
            l = r;
        }
        o.extend_from_slice(&l);
        o.push(b'\n');
    }
    Some(chomp(o))
}
/// omp_hook_put FILE WANT : false when FILE is your own, or could not be written (said)
pub(crate) fn omp_hook_put(f: &[u8], want: &[u8]) -> R<bool> {
    if is_file(f) {
        let d = std::fs::read(bp(f)).unwrap_or_default();
        if d.split(|&c| c == b'\n').next().unwrap_or(b"") != OMP_HOOK_HEAD {
            return Ok(false);
        }
        if want.is_empty() {
            let _ = std::fs::remove_file(bp(f));
            return Ok(true);
        }
        if chomp(d) == want {
            return Ok(true);
        }
    } else if want.is_empty() {
        let _ = std::fs::remove_file(bp(f));
        return Ok(true);
    }
    // (bash's printf > "$f" failing: the shell's words, then it is taken as your own file)
    Ok(crate::sync_files::block_put(f, &cat(&[want, b"\n"])))
}
/// codex_own_hooks : kit's own hooks in Codex's hooks/list answer, and how many it has not trusted
fn own_hooks(a: &[u8]) -> (usize, usize) {
    let (mut l, mut u) = (0, 0);
    let ix = |s: &[u8], t: &[u8]| crate::sh::index_of(s, t).is_some();
    let parts: Vec<&[u8]> = split_on(a, b"{\"key\":");
    for p in parts.iter().skip(1) {
        if !ix(p, b"\"source\":\"user\"") || !cmd_ours(p) {
            continue;
        }
        l += 1;
        if ix(p, b"\"trustStatus\":\"untrusted\"") || ix(p, b"\"trustStatus\":\"modified\"") || !ix(p, b"\"trustStatus\":\"trusted\"") {
            u += 1;
        }
    }
    (l, u)
}
fn split_on<'a>(s: &'a [u8], t: &[u8]) -> Vec<&'a [u8]> {
    let mut o = Vec::new();
    let mut st = 0;
    let mut i = 0;
    while i + t.len() <= s.len() {
        if &s[i..i + t.len()] == t {
            o.push(&s[st..i]);
            i += t.len();
            st = i;
        } else {
            i += 1;
        }
    }
    o.push(&s[st..]);
    o
}
/// /"command":"([^"\\]|\\.)*( sync --hook| handoff-hook| codex-guard)"/
fn cmd_ours(p: &[u8]) -> bool {
    let k = b"\"command\":\"";
    let mut i = 0;
    while let Some(j) = crate::sh::index_of(&p[i..], k) {
        let s = i + j + k.len();
        let mut e = s;
        while e < p.len() && p[e] != b'"' {
            if p[e] == b'\\' {
                if e + 1 >= p.len() {
                    break;
                }
                e += 1;
            }
            e += 1;
        }
        if e < p.len() && p[e] == b'"' {
            let body = &p[s..e];
            if [&b" sync --hook"[..], b" handoff-hook", b" codex-guard"].iter().any(|x| body.ends_with(x)) {
                return true;
            }
        }
        i = i + j + 1;
    }
    false
}
/// codex_hooks_list : Codex's hooks/list answer (a line; nothing when Codex ended or did not answer in 30 s)
fn hooks_list(home: &[u8]) -> B {
    use std::io::{BufRead, BufReader};
    let Some(codex) = crate::sh::in_path("codex") else { return B::new() };
    let Ok(mut ch) = Command::new(codex).arg("app-server").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return B::new() };
    let ver = crate::items::kit_version(&Ck::from_env().lib);
    if let Some(mut i) = ch.stdin.take() {
        let m = cat(&[
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"kit\",\"version\":", &crate::sh::json_s(&ver), b"}}}\n{\"jsonrpc\":\"2.0\",\"method\":\"initialized\"}\n",
            b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"hooks/list\",\"params\":{\"cwds\":[", &crate::sh::json_s(home), b"]}}\n",
        ]);
        let _ = i.write_all(&m);
        // (stdin kept open while it answers, as the fifo is)
        std::mem::forget(i);
    }
    let out = ch.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let Some(o) = out else { return };
        for l in BufReader::new(o).split(b'\n').map_while(Result::ok) {
            if l.starts_with(b"{\"id\":2,") {
                let _ = tx.send(l);
                return;
            }
        }
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap_or_default();
    let _ = ch.kill();
    let _ = ch.wait();
    got
}

/// kit-rs sync-hooks (KIT_COMPACT: the team's compact)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::fallback(c),
    }
}

fn run() -> R<()> {
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let lib = ck.lib.clone().ok_or("check-odd")?;
    let st = State::from_conf(&bp(&p.conf));
    let compact = env("KIT_COMPACT");
    let (codex, omp) = (p.has_codex(), p.has_omp());
    let deny = crate::sync_codex::required_deny(&mut ck)?;
    // (its yaml errors: said where bash's codex_hooks and omp_hook each run required_deny)
    let e_deny = std::mem::take(&mut ck.err);
    let said = |e: &[u8]| {
        if !e.is_empty() {
            let _ = std::io::stderr().lock().write_all(e);
        }
    };
    // codex_hooks's edit
    let hf = crate::sh::join(&p.codex_dir, b"hooks.json");
    let (mut ops, mut changed) = (B::new(), Vec::new());
    if codex {
        for e in [&b"SessionStart"[..], b"UserPromptSubmit", b"PreToolUse"] {
            let hj = match e {
                b"SessionStart" => codex_json(&lib, b"sync --hook", b"10"),
                b"UserPromptSubmit" => codex_json(&lib, b"handoff-hook", b"5"),
                _ => cat(&[b"{\"matcher\":\"Bash|apply_patch\",", &codex_json(&lib, b"codex-guard", b"10")[1..]]),
            };
            let old = st.get(b"hook.codex", e);
            if hj == old {
                continue;
            }
            if !old.is_empty() {
                ops.extend_from_slice(&cat(&[b"rmjson\thooks.", e, b"\t", &old, b"\n"]));
            }
            ops.extend_from_slice(&cat(&[b"addjson\thooks.", e, b"\t", &hj, b"\n"]));
            changed.push((e.to_vec(), hj));
        }
    }
    // omp_compact's reading
    let omp_bin = crate::sh::in_path("omp");
    let ocur: B = if omp && omp_bin.is_some() { omp_cur(&mut ck, &p) } else { B::new() };
    let e_cfg = std::mem::take(&mut ck.err);
    // (no templates/omp-hook.txt: bash's $(omp_hook_js …) is empty, kit's kit.js taken out)
    let js = omp.then(|| omp_hook_js(&lib, &hook_cmd(&lib, b"sync --hook"), &[], &deny, &hook_cmd(&lib, b"handoff-hook"), &hook_cmd(&lib, b"task sendcheck --deny")).unwrap_or_default());

    if codex {
        if !changed.is_empty() {
            if !is_file(&hf) {
                st.set(b"made", &hf, Some(b"1"));
            }
            let ed = Edit { f: bp(&hf), code: crate::claude::STOP };
            let cur = std::fs::read(bp(&hf)).unwrap_or_else(|_| b"{}\n".to_vec());
            if Edit::result(&cur, &ops).is_none() {
                ed.refuse(&cur, &ops, b""); // (json.awk's words, then bash's die)
            }
            ed.apply(&ops)?;
            for (e, hj) in &changed {
                st.set(b"hook.codex", e, Some(hj));
            }
        }
        // codex_own_trust: Codex trusts them all -> nothing to do; else (new or changed, or no answer) once: /hooks in Codex
        if !changed.is_empty() || st.get(b"told", b"codex-guard") == b"ask" {
            let (l, u) = own_hooks(&hooks_list(&p.home));
            if l > 0 && u == 0 {
                let _ = std::fs::remove_file(bp(&crate::sh::join(&p.conf, b"notes/pending/codex-hooks")));
                st.set(b"told", b"codex-guard", Some(b"1"));
            } else if !changed.is_empty() {
                st.set(b"told", b"codex-guard", Some(if l > 0 { b"ask" } else { b"1" }));
                pending_ask(b"codex-hooks", "要你同意：在 Codex 打 /hooks 信任 kit 的 hook（kit sync、context 快滿的提醒、agent 的工具限制）".as_bytes());
            }
        }
        // the team's tools.deny, kept for kit codex-guard
        said(&e_deny);
        let rd = crate::sh::join(&p.conf, b"ctx/required-deny.txt");
        let want = deny.join(&b'\n');
        if !(is_file(&rd) && std::fs::read(bp(&rd)).map(chomp).ok() == Some(want.clone())) {
            let _ = std::fs::create_dir_all(bp(&crate::sh::join(&p.conf, b"ctx")));
            // tmp + rename: a half-written list would hold back less than the team's deny (codex-guard reads it)
            crate::sync_files::clear_tmp(&bp(&rd), b".tmp.");
            let tmp = bp(&cat(&[&rd, format!(".tmp.{}", std::process::id()).as_bytes()]));
            if std::fs::write(&tmp, cat(&[&want, b"\n"])).is_ok() && std::fs::rename(&tmp, bp(&rd)).is_ok() {
                crate::sync_files::wrote();
            }
        }
    }
    if let Some(js) = js {
        said(&e_deny);
        let f = crate::sh::join(&p.omp_dir, b"hooks/pre/kit.js");
        if omp_hook_put(&f, &js)? {
            st.set(b"hook.omp", b"kit.js", Some(b"1"));
        } else if st.get(b"told", b"omp-hook").is_empty() {
            warn(&cat(&[&f, " 是你自己的檔：kit 不動它，omp 開啟時不會自動 kit sync".as_bytes()]));
            st.set(b"told", b"omp-hook", Some(b"1"));
        }
    }
    if let (true, Some(ob)) = (omp, omp_bin) {
        said(&e_cfg);
        omp_compact(&st, &ob, &ocur, &compact);
    }
    Ok(())
}

/// omp_compact's reading: omp's compaction.thresholdPercent (yget | tr -d "\"' \r"; an error in config.yml: in ck.err)
pub(crate) fn omp_cur(ck: &mut Ck, p: &Paths) -> B {
    let v = ck.yget(&crate::sh::join(&p.omp_dir, b"config.yml"), b"compaction.thresholdPercent").join(&b'\n');
    chomp(v.into_iter().filter(|c| !b"\"' \r".contains(c)).collect())
}
/// omp_compact COMPACT (omp at OB, its value now OCUR): the team's compact -> omp's compaction.thresholdPercent, written by
/// omp config set / reset only when it changes; a value kit did not write is yours
pub(crate) fn omp_compact(st: &State, ob: &std::path::Path, ocur: &[u8], compact: &[u8]) {
    let old = st.get(b"compact", b"omp");
    let omp_cfg = |a: &[&str]| Command::new(ob).arg("config").args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !ocur.is_empty() && ocur != old {
        if !old.is_empty() {
            st.del(b"compact", b"omp");
        }
        if !compact.is_empty() && ocur != compact && st.get(b"told", b"compact-omp").is_empty() {
            warn(&cat(&["omp 的 config.yml 已經有自己的 compaction.thresholdPercent（".as_bytes(), ocur, "）：kit 不動它（團隊設的是 ".as_bytes(), compact, "）".as_bytes()]));
            st.set(b"told", b"compact-omp", Some(b"1"));
        }
    } else if !compact.is_empty() {
        if ocur != compact {
            let c = String::from_utf8_lossy(compact).into_owned();
            if omp_cfg(&["set", "compaction.thresholdPercent", &c]) {
                st.set(b"compact", b"omp", Some(compact));
            } else {
                warn(&cat(&[b"omp config set compaction.thresholdPercent ", compact, " 沒有成功".as_bytes()]));
            }
        }
    } else if !ocur.is_empty() {
        if omp_cfg(&["reset", "compaction.thresholdPercent"]) {
            st.del(b"compact", b"omp");
        }
    } else if !old.is_empty() {
        st.del(b"compact", b"omp");
    }
}

/// kit_pending_ask ID TEXT : kit pending add ... --keep --no-task (its words to nowhere), then said
pub(crate) fn pending_ask(id: &[u8], text: &[u8]) {
    // (Windows: this kit-rs, whose kit pending add it is there)
    let sh = if cfg!(windows) { std::env::current_exe().map(|x| crate::sh::pb(&x)).unwrap_or_default() } else { env("KIT_RS_SH") };
    if !sh.is_empty() {
        let o = |b: &[u8]| unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) }.to_os_string();
        let _ = Command::new(o(&sh))
            .args([o(b"pending"), o(b"add"), o(text), o(b"--id"), o(id), o(b"--keep"), o(b"--no-task"), o("kit 這台自己的事".as_bytes())])
            .env("QUIET", "1")
            .env("KIT_TASKS_HERE", "1") // (this machine's own: here, the cards on another machine or not)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    warn(text);
}

#[cfg(test)]
mod t {
    #[test]
    fn codex_lists() {
        let a = br#"{"id":2,"result":{"data":[{"hooks":[{"key":"a","source":"user","command":"'/k/kit' sync --hook","trustStatus":"trusted"},{"key":"b","source":"user","command":"'/k/kit' codex-guard","trustStatus":"modified"},{"key":"c","source":"user","command":"x \"q\" handoff-hook","trustStatus":"trusted"},{"key":"d","source":"system","command":"kit sync --hook"}]}]}}"#;
        assert_eq!(super::own_hooks(a), (3, 1));
        assert_eq!(super::own_hooks(b""), (0, 0));
    }
}
