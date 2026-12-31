//! is Claude saving its transcript? kit sync --hook under a fake claude started with a chosen environment; the session it
//! notes in its tab's tab.tsv (tests/sh/transcript.sh, tests/ps/transcript.ps1). The fake claude: Linux bash under the name
//! claude, macOS a tiny C program (ps -E shows no environment of Apple's own programs), Windows a copy of cmd.exe.
use crate::ctx::{json, Ctx, Out};
use std::path::{Path, PathBuf};

/// INNER (a shell's line; Windows: a .cmd's) run by the fake claude FC, its stdout and stderr. Unix: under an sh of its own, so
/// the claude's parent ($PPID, the tab's pid) is not the runner (KIT_PROC_TOP); kit-rs straight under the claude, as kit is
/// now
fn fcl(t: &Ctx, fc: &Path, inner: &str) -> Out {
    let c = fc.display().to_string();
    if t.win() {
        let f = fc.parent().unwrap().join("run.cmd");
        t.w(&f, format!("{inner}\r\n"));
        return t.run(&c, &["/d", "/c", &f.display().to_string()]);
    }
    if t.mac() {
        t.run("sh", &["-c", "\"$0\" \"$1\"; :", &c, &inner])
    } else {
        t.run("sh", &["-c", "\"$0\" -c \"$1; :\"; :", &c, &inner])
    }
}
/// HOME (Windows: USERPROFILE and kit.cmd's AGENTKIT_CONFIG too) H
fn home(t: &mut Ctx, h: &Path) {
    t.env("HOME", h);
    if t.win() {
        t.env("USERPROFILE", h);
        t.env("AGENTKIT_CONFIG", h.join(".config/agentkit"));
    }
}
fn home_back(t: &mut Ctx, h: &Path) {
    t.env("HOME", h);
    if t.win() {
        t.env("USERPROFILE", h);
        t.unenv("AGENTKIT_CONFIG");
    }
}
/// kit sync --hook (its stdout) run by the fake claude started with ENVS; HOOK_CHILD: the hook's own environment has CHILD_SESSION=1
fn tc(t: &mut Ctx, fc: &Path, th: &Path, envs: &[(&str, &str)], hook_child: bool) -> Out {
    let h0 = t.home();
    for v in ["CLAUDE_CODE_CHILD_SESSION", "CLAUDE_CODE_FORCE_SESSION_PERSISTENCE", "KIT_TRANSCRIPT_CHECK"] {
        t.unenv(v);
    }
    home(t, th);
    for (k, v) in envs {
        t.env(k, v);
    }
    let k = t.kit_rs().display().to_string();
    let inner = match (t.win(), hook_child) {
        (true, true) => format!("@\"%ComSpec%\" /d /c \"set CLAUDE_CODE_CHILD_SESSION=1& \"{k}\" sync --hook\" 2>nul"),
        (true, false) => format!("@\"{k}\" sync --hook 2>nul"),
        (false, true) => format!("CLAUDE_CODE_CHILD_SESSION=1 '{k}' sync --hook 2>/dev/null"),
        (false, false) => format!("'{k}' sync --hook 2>/dev/null"),
    };
    let o = fcl(t, fc, &inner);
    for (k, _) in envs {
        t.unenv(k);
    }
    t.env("KIT_TRANSCRIPT_CHECK", "0");
    home_back(t, &h0);
    o
}
/// the session kit sync --hook notes in tab t5's tab.tsv (its pid PID), run by the fake claude (NEST: a claude under a claude)
fn ts(t: &mut Ctx, fc: &Path, th: &Path, sid: &str, pid: &str, nest: bool) -> String {
    let tt = th.join(".config/agentkit/tabs/t5");
    let h0 = t.home();
    t.unenv("CLAUDE_CODE_CHILD_SESSION");
    t.unenv("HC_TERMINAL_ID");
    home(t, th);
    t.env("KIT_TAB", "t5");
    let k = t.kit_rs().display().to_string();
    let j = format!("{{\"session_id\":\"{sid}\",\"source\":\"startup\"}}");
    if t.win() {
        t.w(&tt.join("tab.tsv"), format!("tool\tclaude\npid\t{pid}\n"));
        if nest {
            let inn = fc.parent().unwrap().join("inner.cmd");
            t.w(&inn, format!("@echo {j}| \"{k}\" sync --hook\r\n"));
            fcl(t, fc, &format!("@\"{}\" /d /c \"{}\"", fc.display(), inn.display()));
        } else {
            fcl(t, fc, &format!("@echo {j}| \"{k}\" sync --hook"));
        }
    } else {
        let tsv = tt.join("tab.tsv").display().to_string();
        let w = |p: &str| format!("printf 'tool\\tclaude\\npid\\t%s\\n' {p} > '{tsv}'; ");
        if !nest {
            fcl(t, fc, &format!("{}printf '%s' '{j}' | '{k}' sync --hook", w(pid)));
        } else {
            // a claude that started itself again (#223: the trust prompt's "start without it"): the hook's claude under another, the tab's pid above both
            let (up, in2) = if t.mac() {
                ("$(ps -o ppid= -p $PPID | tr -d \" \")".to_string(), format!("exec '{}'", fc.display()))
            } else {
                ("$PPID".to_string(), format!("'{}' -c", fc.display()))
            };
            let je = j.replace('"', "\\\"");
            fcl(t, fc, &format!("{}{in2} \"printf '%s' '{je}' | '{k}' sync --hook; :\"", w(&up)));
        }
    }
    t.unenv("KIT_TAB");
    home_back(t, &h0);
    let s = t.read(&tt.join("tab.tsv"));
    let v: Vec<&str> = s.lines().filter_map(|l| l.strip_prefix("session\t")).collect();
    v.join("\n")
}

pub fn run(t: &mut Ctx) {
    let (fc_d, th) = (t.dir().join("fake-claude"), t.dir().join("tch"));
    std::fs::create_dir_all(&fc_d).unwrap();
    std::fs::create_dir_all(th.join(".claude")).unwrap();
    let fc: PathBuf = if t.win() {
        let f = fc_d.join("claude.exe");
        let sr = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let _ = std::fs::copy(sr.join("System32").join("cmd.exe"), &f);
        f
    } else if t.mac() {
        let f = fc_d.join("claude");
        t.w(&fc_d.join("c.c"), "#include <stdlib.h>\nint main(int c, char **v) { return system(v[1]) == 0 ? 0 : 1; }\n");
        let _ = std::process::Command::new("cc").arg("-o").arg(&f).arg(fc_d.join("c.c")).stderr(std::process::Stdio::null()).status();
        f
    } else {
        let f = fc_d.join("claude");
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(["/bin/bash", "/usr/bin/bash"].into_iter().find(|b| Path::new(b).exists()).unwrap_or("/bin/bash"), &f);
        f
    };
    if !fc.exists() {
        return t.skip("transcript check: no C compiler on this Mac");
    }
    let o = tc(t, &fc, &th, &[], false);
    t.check("transcript: a normal claude: nothing said", o.text().trim().is_empty(), &[&o]);
    let o = tc(t, &fc, &th, &[("CLAUDE_CODE_CHILD_SESSION", "1")], false);
    let j = o.text().trim().to_string();
    t.check(
        "transcript: claude started with CHILD_SESSION=1: warned, as JSON for Claude",
        (t.win() || o.rc == 0) && json(&j, "hookSpecificOutput.hookEventName") == "SessionStart" && json(&j, "systemMessage").contains("/resume"),
        &[&o],
    );
    let o = tc(t, &fc, &th, &[("CLAUDE_CODE_CHILD_SESSION", "1"), ("CLAUDE_CODE_FORCE_SESSION_PERSISTENCE", "1")], false);
    t.check("transcript: ... and FORCE_SESSION_PERSISTENCE=1 too: nothing said", o.text().trim().is_empty(), &[&o]);
    let o = tc(t, &fc, &th, &[], true);
    t.check("transcript: the hook's own CHILD_SESSION=1 (Claude gives it to every hook) is not looked at", o.text().trim().is_empty(), &[&o]);
    let o = tc(t, &fc, &th, &[("CLAUDE_CODE_CHILD_SESSION", "1"), ("KIT_TRANSCRIPT_CHECK", "0")], false);
    t.check("transcript: KIT_TRANSCRIPT_CHECK=0: nothing said", o.text().trim().is_empty(), &[&o]);
    t.w(&th.join(".claude/settings.json"), "{\"hooks\":{\"SessionStart\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"~/.claude/hooks/transcript-check.sh\"}]}]}}\n");
    let o = tc(t, &fc, &th, &[("CLAUDE_CODE_CHILD_SESSION", "1")], false);
    t.check("transcript: your own transcript-check hook: kit says nothing (no second warning)", o.text().trim().is_empty(), &[&o]);
    // the session Claude gives the hook (stdin) goes in the tab.tsv of the tab this claude is (its pid, or the one above:
    // the kit waiting for it), for kit tab resume; a claude whose tab's pid is another's (claude -p inside it) writes nothing
    std::fs::create_dir_all(th.join(".config/agentkit/tabs/t5")).unwrap();
    let me = std::process::id().to_string(); // (Windows: the tab's pid the runner, claude.exe's parent)
    let g1 = ts(t, &fc, &th, "s-1", if t.win() { me.as_str() } else { "$PPID" }, false);
    let g2 = ts(t, &fc, &th, "s-2", "1", false);
    t.check(
        "transcript: sync --hook notes Claude's session in its tab's tab.tsv (kit tab resume); not for a claude that is not the tab's",
        g1 == "s-1" && g2.is_empty(),
        &[&g1, &g2],
    );
    let g3 = ts(t, &fc, &th, "s-3", &me, true);
    t.check("transcript: sync --hook under a claude that started itself again (two claudes in a row): the session noted still (#223)", g3 == "s-3", &[&g3]);
    // (#809) a fork not spoken to is saved nowhere: the conversation it came from kept as parent; a new conversation has none
    if !t.win() {
        let tsv = th.join(".config/agentkit/tabs/t5/tab.tsv");
        t.w(&th.join(".claude/projects/-x/s-old.jsonl"), "{}\n");
        let (h0, k) = (t.home(), t.kit_rs().display().to_string());
        home(t, &th);
        t.env("KIT_TAB", "t5");
        let mut got = Vec::new();
        for (was, parent, new, source) in [("s-old", "", "s-fork", "resume"), ("s-fork", "parent\\ts-old\\n", "s-fork2", "resume"), ("s-fork2", "parent\\ts-old\\n", "s-new", "clear"), ("s-old", "", "s-fork", "fork"), ("s-fork", "parent\\ts-old\\n", "s-fork2", "fork"), ("s-fork2", "parent\\ts-old\\n", "s-new", "startup")] {
            let j = format!("{{\"session_id\":\"{new}\",\"source\":\"{source}\"}}");
            fcl(t, &fc, &format!("printf 'tool\\tclaude\\nsession\\t{was}\\n{parent}pid\\t%s\\n' $PPID > '{}'; printf '%s' '{j}' | '{k}' sync --hook", tsv.display()));
            got.push(t.read(&tsv));
        }
        t.unenv("KIT_TAB");
        home_back(t, &h0);
        let has = |s: &str, l: &str| s.lines().any(|x| x == l);
        t.check(
            "transcript: sync --hook on a resume that gave a new id (source resume, or fork as Claude says now, #1362) notes the saved conversation before it as parent (kept through a second fork); a new conversation: none (#809)",
            got.len() == 6 && got.chunks(3).all(|g| has(&g[0], "session\ts-fork") && has(&g[0], "parent\ts-old") && has(&g[1], "session\ts-fork2") && has(&g[1], "parent\ts-old") && has(&g[2], "session\ts-new") && !g[2].contains("s-old")),
            &[&got.join("--\n")],
        );
    }
}
