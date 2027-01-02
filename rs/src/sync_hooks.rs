//! kit sync's hooks for Codex and omp (apply_claude's part, unix/kit's codex_hooks, omp_hook, omp_compact): kit's
//! entries in ~/.codex/hooks.json (one json_edit, state.tsv after), whether Codex trusts them (codex_own_trust: Codex's
//! app-server asked, else a question once), the team's deny rules kept for kit codex-guard (ctx/required-deny.txt), omp's
//! hook module (templates/omp-hook.txt) and the team's compact in omp's config (omp config set / reset). As bash: the yaml
//! errors of machine.yaml, the sources' kit.yaml and omp's config.yml said where bash reads them, no template: kit's kit.js
//! taken out, an edit json.awk refuses: its words, kit stops (5).
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::{hook_json, Edit};
use crate::hook_trust::{self, Trust, Want};
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

pub(crate) const OMP_HOOK_HEAD: &[u8] = b"// kit's omp hook: written by kit (agentkit); edits here are overwritten.";

/// kit's hooks in Codex: event, kit's words, seconds, matcher. The same as Claude's (claude.rs HOOKS) but what LACKS says
const OWN: [(&str, &str, &str, Option<&str>); 6] = [
    ("SessionStart", "sync --hook", "10", None),
    ("UserPromptSubmit", "handoff-hook", "5", None),
    ("PreToolUse", "codex-guard", "10", Some("Bash|apply_patch")),
    ("Stop", "task stopcheck --hook", "10", None),
    ("PostToolUse", "task stopcheck --mid", "10", None),
    ("SubagentStop", "subagent-hook", "10", None),
];
/// those, as kit sync writes them (LIB: kit's folder of templates)
fn own_want(lib: &std::path::Path) -> Vec<Want> {
    OWN.iter().map(|&(ev, a, secs, matcher)| Want { ev, matcher, cmd: hook_cmd(lib, a.as_bytes()), secs }).collect()
}
/// Codex's answer A (hooks/list) has kit's own on, trusted, as this kit writes them: ALL, or the one before a command
pub(crate) fn own_on(a: &[u8], all: bool) -> bool {
    let (mut want, f) = (own_want(&crate::run::lib()), crate::sh::pb(&crate::rest::codex_home().join("hooks.json")));
    want.retain(|w| all || w.ev == "PreToolUse");
    let r = hook_trust::rows(a, &want, &f, cfg!(windows));
    !want.is_empty() && r.len() == want.len() && r.iter().all(|x| x.on && x.trust == Trust::Yes)
}
/// the one before a command, run as Codex runs it on a command no cell may run: it says no (a hook that is not there, breaks or is
/// late lets the command through)
#[cfg(unix)]
pub(crate) fn guard_says_no() -> bool {
    let Some(w) = own_want(&crate::run::lib()).into_iter().find(|w| w.ev == "PreToolUse") else { return false };
    let Ok(mut c) = Command::new("sh").arg("-c").arg(bp(&w.cmd)).env(crate::fence::BOXED, "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return false };
    let _ = c.stdin.take().map(|mut i| i.write_all(br#"{"hook_event_name":"PreToolUse","cwd":"/","tool_name":"Bash","tool_input":{"command":"nmap localhost"}}"#));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(w.secs.parse().unwrap_or(10));
    while !matches!(c.try_wait(), Ok(Some(_))) {
        if std::time::Instant::now() > end {
            let _ = (c.kill(), c.wait());
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    c.wait_with_output().is_ok_and(|o| crate::hook::json_unq(&crate::hook::json_at(&o.stdout, &[b"hookSpecificOutput", b"permissionDecision"])) == b"deny")
}
#[cfg(not(unix))]
pub(crate) fn guard_says_no() -> bool {
    false
}
/// Claude's that Codex is without, each with why: one more in Claude goes into OWN, or here
#[cfg(test)]
const LACKS: [(&str, &str, &str); 5] = [
    ("PostToolUseFailure", "task stopcheck --mid", "Codex has no such event: its PostToolUse runs after a command that failed too"),
    ("PreToolUse", "task sendcheck --hook", "codex-guard asks the same (hook.rs sendcheck) and the role's tools besides"),
    ("PreCompact", "compact-hook", "Codex runs one but takes no words for its summary from it; what a summary loses is given back after it (SessionStart, compact)"),
    ("StopFailure", "claude-token hit --hook", "Codex has no such event: the patrol reads its limit from its own record (hooks.rs codex_limit)"),
    ("Notification", "office patrol --stuck-hook", "a cell kit puts Codex in asks nobody (approval never); kit does not read its prompts"),
];

fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
/// hook_cmd [ARGS]
pub(crate) fn hook_cmd(lib: &std::path::Path, a: &[u8]) -> B {
    crate::claude::claude_cmd(lib, a)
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
    let d = crate::nf::read(t).ok()?;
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
        let d = crate::nf::read(bp(f)).unwrap_or_default();
        if d.split(|&c| c == b'\n').next().unwrap_or(b"") != OMP_HOOK_HEAD {
            return Ok(false);
        }
        if want.is_empty() {
            let _ = crate::nf::remove_file(bp(f));
            return Ok(true);
        }
        if chomp(d) == want {
            return Ok(true);
        }
    } else if want.is_empty() {
        let _ = crate::nf::remove_file(bp(f));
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
/// "command":"… <one of OWN's words>"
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
            if OWN.iter().any(|x| body.strip_suffix(x.1.as_bytes()).is_some_and(|b| b.ends_with(b" "))) {
                return true;
            }
        }
        i = i + j + 1;
    }
    false
}
/// kit-rs sync-hooks (KIT_COMPACT: the team's compact)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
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
        for (e, a, t, m) in OWN {
            let e = e.as_bytes();
            let hj = codex_json(&lib, a.as_bytes(), t.as_bytes());
            let hj = m.map_or_else(|| hj.clone(), |m| cat(&[b"{\"matcher\":\"", m.as_bytes(), b"\",", &hj[1..]]));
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
            let cur = crate::nf::read(bp(&hf)).unwrap_or_else(|_| b"{}\n".to_vec());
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
            // (#1382) on an account that says so, kit trusts its own: what it wrote, compared field by field (hook_trust.rs)
            let want = own_want(&lib);
            let rows = |a: &[u8]| hook_trust::rows(a, &want, &hf, cfg!(windows));
            let may = hook_trust::allowed(&p.conf, &p.home, &lib, &hf);
            let did = std::cell::RefCell::new(Vec::new());
            let a = crate::sync_plugins::codex_hooks_trusted(&p.home, &|a| {
                let r = rows(a);
                let k = hook_trust::picks(&r);
                if may.is_err() || k.is_empty() {
                    return B::new();
                }
                *did.borrow_mut() = k.iter().map(|x| format!("{}（{}）", x.ev, if x.trust == Trust::New { "第一次" } else { "內容改了" })).collect();
                hook_trust::state(&k)
            });
            let r = rows(&a);
            let all = r.len() == want.len() && r.iter().all(|x| x.trust == Trust::Yes);
            let did = did.into_inner();
            if !did.is_empty() {
                // (one the person turned off is left as it is: not one Codex did not take)
                let off: Vec<&str> = r.iter().filter(|x| !x.on && x.trust != Trust::Yes).map(|x| x.ev).collect();
                let took = r.len() == want.len() && r.iter().all(|x| !x.on || x.trust == Trust::Yes);
                let how = match took {
                    true if off.is_empty() => "Codex 已信任（跟這一版 kit 寫的逐欄一樣）".to_string(),
                    true => format!("Codex 已信任（跟這一版 kit 寫的逐欄一樣）；你停用的 {} 沒動", off.join("、")),
                    false => "寫了信任，Codex 沒有全部收下".to_string(),
                };
                crate::sync_plugins::say(format!("  kit 自己的 hook {}：{how}", did.join("、")).as_bytes());
            } else if let (false, Err(Some(w))) = (all, may) {
                warn(format!("kit 自己的 hook 這次不自動信任：{w}").as_bytes());
            }
            let (l, u) = own_hooks(&a);
            // (one whose command was changed is not counted as kit's by own_hooks: the others alone are not all of them)
            if all || (l >= want.len() && u == 0) {
                let _ = crate::nf::remove_file(bp(&crate::sh::join(&p.conf, b"notes/pending/codex-hooks")));
                st.set(b"told", b"codex-guard", Some(b"1"));
            } else if !changed.is_empty() {
                st.set(b"told", b"codex-guard", Some(if l > 0 { b"ask" } else { b"1" }));
                pending_ask(b"codex-hooks", "要你同意：在 Codex 打 /hooks 信任 kit 的 hook（kit sync、context 快滿的提醒、agent 的工具限制、停下前和途中的提醒、子 agent 做完的通知）".as_bytes());
            }
        }
        // the team's tools.deny, kept for kit codex-guard
        said(&e_deny);
        let rd = crate::sh::join(&p.conf, b"ctx/required-deny.txt");
        let want = deny.join(&b'\n');
        if !(is_file(&rd) && crate::nf::read(bp(&rd)).map(chomp).ok() == Some(want.clone())) {
            let _ = crate::nf::create_dir_all(bp(&crate::sh::join(&p.conf, b"ctx")));
            // tmp + rename: a half-written list would hold back less than the team's deny (codex-guard reads it)
            crate::sync_files::clear_tmp(&bp(&rd), b".tmp.");
            let tmp = bp(&cat(&[&rd, format!(".tmp.{}", std::process::id()).as_bytes()]));
            if crate::nf::write(&tmp, cat(&[&want, b"\n"])).is_ok() && crate::nf::rename(&tmp, bp(&rd)).is_ok() {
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
    let sh = crate::hooks::kit_exe().into_encoded_bytes();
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
        let a = br#"{"hooks":[{"key":"a","source":"user","command":"'/k/kit' task stopcheck --hook","trustStatus":"trusted"},{"key":"b","source":"user","command":"'/k/kit' task stopcheck --mid","trustStatus":"trusted"},{"key":"c","source":"user","command":"/x/my-subagent-hook","trustStatus":"trusted"}]}"#;
        assert_eq!(super::own_hooks(a), (2, 0));
    }
    /// what runs in a cell does not go by the program in it: each of Claude's hooks is Codex's too, or it is said why not
    #[test]
    fn each_hook_of_claudes_is_codexs_or_said_why_not() {
        for (ev, a, ..) in crate::claude::HOOKS {
            let (own, lacks) = (super::OWN.iter().any(|x| (x.0, x.1) == (ev, a)), super::LACKS.iter().filter(|x| (x.0, x.1) == (ev, a) && !x.2.is_empty()).count());
            assert!(own != (lacks == 1), "{ev} {a}: in Codex {own}, said why not {lacks}");
        }
        assert!(super::LACKS.iter().all(|x| crate::claude::HOOKS.iter().any(|h| (h.0, h.1) == (x.0, x.1))));
    }
}
