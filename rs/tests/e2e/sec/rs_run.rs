//! kit run, kit open by kit-rs (tests/sh/rs-run.sh; #291) leave the very bytes bash leaves. Each step run through unix/kit with
//! kit-rs (the inputs it does not take: its KIT_RS_LOG) on a copy of the state, with only the environment set here (env -i):
//! stdout, stderr, exit code, the whole state (kit's own, the sources, the home the tools read, TMPDIR's kit-run folders; gtree's
//! sha256s) and what the tool got (fake claude, codex, omp first on PATH: their arguments, environment, the files and folders
//! the arguments name) against bash's, kept in tests/gold/rs-run (lib.sh's gold, #357). Pids, kit-run.XXXXXX, the tab's made and
//! state.tsv's times aside. The state is kit init'ed first (a fixture, as the gold's was), the next step goes on
//! from kit-rs's.
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

fn script(c: &Ctx, p: &Path, body: &str) {
    c.w(p, body);
    chmod(p, 0o755);
}
fn has_line(x: &str, l: &str) -> bool {
    x.lines().any(|y| y == l)
}

/// perl's s/kit-run\.[A-Za-z0-9]{6}/kit-run.X/g
fn kit_run_x(x: &[u8]) -> Vec<u8> {
    let (k, mut o, mut i) = (b"kit-run.", Vec::with_capacity(x.len()), 0);
    while i < x.len() {
        if x[i..].starts_with(k) && x.len() >= i + 14 && x[i + 8..i + 14].iter().all(|b| b.is_ascii_alphanumeric()) {
            o.extend_from_slice(b"kit-run.X");
            i += 14;
        } else {
            o.push(x[i]);
            i += 1;
        }
    }
    o
}

/// each line of F (its newline kept) through ED
fn by_line(c: &Ctx, f: &Path, ed: impl Fn(&str) -> String) {
    let x = c.read(f);
    c.w(f, x.split_inclusive('\n').map(|l| match l.strip_suffix('\n') { Some(b) => ed(b) + "\n", None => ed(l) }).collect::<String>());
}

/// state.tsv's times (when each file was written): ver and dir:…:ver's third field "a b c" as "a T c"
fn st_times(c: &Ctx, f: &Path) {
    if !f.is_file() {
        return;
    }
    by_line(c, f, |l| {
        let mut v: Vec<String> = l.split('\t').map(String::from).collect();
        if v[0] == "ver" || (v[0].starts_with("dir:") && v[0].ends_with(":ver") && v[0].len() >= 8) {
            while v.len() < 3 {
                v.push(String::new());
            }
            let a: Vec<&str> = v[2].split_whitespace().collect();
            v[2] = format!("{} T {}", a.first().unwrap_or(&""), a.get(2).unwrap_or(&""));
        }
        v.join("\t")
    });
}

/// norm DIR: pids, kit-run.XXXXXX, times made the same, kit-codex.XXXXXX left out
fn norm(c: &Ctx, d: &Path) {
    let tabs = d.join("conf/tabs");
    for t in ls_a(&tabs) {
        let (td, f) = (tabs.join(&t), tabs.join(&t).join("tab.tsv"));
        if t.starts_with('.') || !f.is_file() || std::fs::symlink_metadata(&td).is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        by_line(c, &f, |l| {
            let num = |p: &str| l.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            if num("pid\t") { "pid\tPID".into() } else if num("made\t") { "made\tT".into() } else { l.to_string() }
        });
    }
    let run = d.join("conf/run");
    for f in ls_a(&run) {
        let p = run.join(&f);
        if f.starts_with("PID.") || f.starts_with('.') || !p.exists() {
            continue;
        }
        let _ = std::fs::rename(&p, run.join(format!("PID.{}", c.read(&p).trim_end_matches('\n'))));
    }
    let tmp = d.join("tmp");
    for f in ls_a(&tmp) {
        // (bash's talk with codex app-server cut short (a SIGPIPE when the fake ends first) leaves these, by chance)
        if f.strip_prefix("kit-codex.").is_some_and(|r| r.chars().count() >= 6) {
            rm_rf(&tmp.join(&f));
        }
    }
    for f in ls_a(&tmp) {
        let p = tmp.join(&f);
        if !f.strip_prefix("kit-run.").is_some_and(|r| r.chars().count() == 6) || !p.exists() {
            continue;
        }
        if tmp.join("kit-run.X").exists() {
            rm_rf(&p);
        } else {
            let _ = std::fs::rename(&p, tmp.join("kit-run.X"));
        }
    }
    st_times(c, &d.join("conf/state.tsv"));
}

struct R<'a> {
    c: &'a Ctx,
    t: PathBuf,
    p: PathBuf,
    sr: PathBuf,
    fb: PathBuf,
    noc: PathBuf,
    sysp: String,
    kenv: Vec<String>,
    u0: String,
}

impl R<'_> {
    /// one step on a copy of SR at P (kit-rs through unix/kit), its out, err, code in T/o.r, e.r, c.r, its state T/s.r; what
    /// kit-rs gave back to bash: its KIT_RS_LOG (T/fall)
    fn runk(&self, e: &str, args: &[String]) {
        let (c, p, t) = (self.c, &self.p, &self.t);
        let ps = s(p);
        let (mut cd, mut path, mut ee) = (p.clone(), format!("{}:{}", s(&self.fb), self.sysp), vec![]);
        rm_rf(p);
        cp_r(&self.sr, p);
        for x in e.split(';').filter(|x| *x != "-") {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match k {
                "RM" => {
                    let _ = std::fs::remove_file(p.join(v));
                }
                "CD" => cd = p.join(v),
                "DRY" => ee.push("KIT_DRY_RUN=1".to_string()),
                "RC" => ee.push(format!("FAKE_RC={v}")),
                "NOC" => path = format!("{}:{}", s(&self.noc), self.sysp),
                "LINK" => ln_s("../../elsewhere/tl", &p.join("conf/tabs/tl")),
                "LOCK" => {
                    let _ = std::fs::create_dir_all(p.join("conf/sync.lock"));
                }
                _ => ee.push(x.to_string()),
            }
        }
        c.w(&t.join("fall"), "");
        let mut env = vec!["-i".to_string()];
        env.extend(self.kenv.iter().cloned());
        env.extend(ee);
        env.extend([
            "LANG=C.UTF-8".to_string(),
            format!("USER={}", self.u0),
            format!("LOGNAME={}", self.u0),
            format!("HOME={ps}/home"),
            format!("AGENTKIT_CONFIG={ps}/conf"),
            format!("AGENTKIT_SOURCES={ps}/kitsrc"),
            format!("TMPDIR={ps}/tmp"),
            format!("TOOL_LOG={ps}/tool.log"),
            format!("PATH={path}"),
            format!("KIT_RS_LOG={}", s(&t.join("fall"))),
            format!("KIT_RS={}", s(&c.kit_rs())),
        ]);
        let mut a = vec![format!("{}/tests/../unix/kit", s(&c.repo()))];
        a.extend(args.iter().cloned());
        let rc = run_in(c, &cd, &env, &a, None, &t.join("o.r"), &t.join("e.r"));
        c.w(&t.join("c.r"), format!("{rc}\n"));
        for x in ["o.r", "e.r"] {
            c.w(&t.join(x), kit_run_x(&bytes(&t.join(x))));
        }
        norm(c, p);
        rm_rf(&t.join("s.r"));
        let _ = std::fs::rename(p, t.join("s.r"));
    }
    /// a step as one text: out, err, code, the state (gtree; kit pending's questions, with their time in them, left out)
    fn rpack(&self, g: &Gold) -> Vec<u8> {
        let mut o = vec![];
        for x in ["o", "e", "c"] {
            o.extend(format!("@@ {x}\n").into_bytes());
            o.extend(bytes(&self.t.join(format!("{x}.r"))));
            o.push(b'\n');
        }
        o.extend(b"@@ s\n");
        o.extend(g.tree(&self.t.join("s.r")).lines().filter(|l| !pending_line(l)).flat_map(|l| format!("{l}\n").into_bytes()).collect::<Vec<u8>>());
        o
    }
}

/// grep -E '^[a-z] (.*/)?pending(/| |$)': a gtree line of a path named pending (or below one)
fn pending_line(l: &str) -> bool {
    let b = l.as_bytes();
    if b.len() < 2 || !b[0].is_ascii_lowercase() || b[1] != b' ' {
        return false;
    }
    let r = &l[2..];
    r.match_indices("pending").any(|(i, _)| (i == 0 || r.as_bytes()[i - 1] == b'/') && matches!(r.as_bytes().get(i + 7), None | Some(b'/') | Some(b' ')))
}

pub fn run(c: &mut Ctx) {
    assert!(pending_line("d pending") && pending_line("f conf/pending/q1 ab") && pending_line("d a/pending") && !pending_line("f conf/pendings ab") && !pending_line("f xpending ab"));
    if c.win() {
        return c.skip("kit run, open by kit-rs against bash's kept output: Linux's");
    }
    umask022();
    let mut g = Gold::new(c, "rs-run");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-run");
    }
    if !c.run("sh", &["-c", "command -v perl"]).text().contains("perl") {
        return c.skip("kit-rs run, open: no perl here (the fake tools use it)");
    }
    let t = c.dir();
    let pid = std::process::id().to_string(); // (lib.sh's $$: KIT_PROC_TOP, kit-run.live1's .kit-pid; in the state as @PID@)
    g.add("PID", &pid);
    let rs = s(&c.kit_rs());
    let rev = match c.read(&c.repo().join("unix/.rev")).trim() {
        "" => c.git(&c.repo(), &["rev-parse", "HEAD"]),
        x => x.to_string(),
    };

    // the fake tools: what they got, pids and kit-run.XXXXXX made the same
    let (fb, noc) = (t.join("rbin"), t.join("rbin2"));
    let fake = r#"#!/bin/sh
[ "$*" = --version ] && { echo "9.9.9 (fake)"; exit 0; }   # (kit sync asks it, kit-rs's and bash's not alike)
{ echo "== ${0##*/} $#"
  for a in "$@"; do printf 'arg: %s\n' "$a"; done
  case " $* " in *" --append-system-prompt"*|*" developer_instructions="*)   # (kit sync's own calls, --version, plugin …: their arguments only)
      env | LC_ALL=C sort | grep -v -e '^KIT_RS=' -e '^KIT_RS_LOG=';; esac
  for a in "$@"; do
      if [ -f "$a" ]; then echo "-- file $a"; cat "$a"; echo "--"
      elif [ -d "$a" ]; then echo "-- dir $a"; ( cd "$a" && find . | LC_ALL=C sort | while IFS= read -r f; do printf '%s %s\n' "$(ls -ld "$f" | cut -c1-10)" "$f"; done ); fi
  done
  echo "-- run/"; ls "$AGENTKIT_CONFIG/run" 2>/dev/null
  for d in "$TMPDIR"/kit-run.*; do [ -f "$d/.kit-pid" ] && echo "kit-pid $(cat "$d/.kit-pid")"; done | perl -pe "s/\\b$PPID\\b/PPID/g" | LC_ALL=C sort
} | perl -pe "s/\\b$PPID\\b/PPID/g; s/\\b$$\\b/PID/g; s/kit-run\\.[A-Za-z0-9]{6}/kit-run.X/g" >> "$TOOL_LOG"
exit ${FAKE_RC:-0}
"#;
    for x in ["claude", "codex", "omp"] {
        script(c, &fb.join(x), fake);
    }
    for x in ["codex", "omp"] {
        script(c, &noc.join(x), fake);
    }
    script(c, &t.join("stubhc/hc"), "#!/bin/sh\nexit 1\n"); // (lib.sh's: on the steps' PATH)

    // the state: a source, kit init'ed by bash at P, a rule for the account, a skill for work/w1
    let (p, sr) = (t.join("rstate"), t.join("rsr"));
    let ts = p.join("src/team");
    for d in ["rules", "skills/s1/__pycache__", "skills/s2", "mcp", "agents", "plugins/p1/.claude-plugin"] {
        let _ = std::fs::create_dir_all(ts.join(d));
    }
    for d in ["conf", "home/.claude", "home/.codex", "home/.omp/agent", "work/w1", "tmp/kit-run.dead1", "tmp/kit-run.live1", "tmp/real1", "elsewhere"] {
        let _ = std::fs::create_dir_all(p.join(d));
    }
    let w = |f: &str, x: &str| c.w(&ts.join(f), x);
    w("rules/r1.md", "# r1\n");
    w("rules/r2.md", "# r2\n");
    w("skills/s1/SKILL.md", "---\nname: s1\ndescription: \"first skill\"\n---\nbody\n");
    w("skills/s1/run.py", "print(1)\n");
    w("skills/s1/__pycache__/x.pyc", "");
    w("skills/s1/a.pyc", "");
    chmod(&ts.join("skills/s1/run.py"), 0o664);
    w("skills/s2/SKILL.md", "---\nname: s2\ndescription: second\n---\n");
    w("mcp/m1.yaml", "command: node\nargs: [srv.js, \"~/x\"]\nenv:\n  TOKEN: ${TOKEN}\n  MODE: \"a${B}c\"\n");
    w("mcp/m2.yaml", "type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: \"Bearer ${T}\"\n  X-Lit: v\n");
    w("mcp/m3.yaml", "type: sse\nurl: https://e.example/s\n");
    w("plugins/p1/.claude-plugin/plugin.json", "{\"name\": \"p1\"}\n");
    w(
        "agents/ag.md",
        "---\nname: ag\ndescription: test agent\nrules: [r1, r2]\nskills: [s1, s2, nosuch]\nmcp: [m1, m2, m3, nom]\nplugins: [p1, nop]\ntools:\n  only: [Read, Bash, Grep]\n  deny: [WebFetch, \"Bash(rm:*)\", mcp__m1__drop, Foo(y)]\n---\nYou are ag. \"quoted\" \\ back\r\n\nlast\n",
    );
    w("agents/plain.md", "---\nname: plain\ndescription: nothing\n---\nplain body");
    w("agents/badhdr.md", "---\nname: badhdr\nskills: [s1\n---\nx\n");
    w("agents/evil.md", "---\nname: evil\nrules: [r1]\nskills: [s1, ../../elsewhere]\n---\nx\n");
    w("agents/glob.md", "---\nname: glob\nskills: [\"s*\"]\n---\nx\n");
    w("kit.yaml", "name: team\n");
    c.w(&p.join("tmp/kit-run.dead1/.kit-pid"), "999999\n");
    c.w(&p.join("tmp/kit-run.live1/.kit-pid"), format!("{pid}\n"));
    c.w(&p.join("tmp/real1/.kit-pid"), "999999\n");
    ln_s("real1", &p.join("tmp/kit-run.link1"));
    let ps = s(&p);
    let kit = format!("{}/tests/../unix/kit", s(&c.repo()));
    let path0 = c.run("printenv", &["PATH"]).text().to_string();
    let benv = vec![
        "-u".to_string(),
        "KIT_TAB".into(),
        "-u".into(),
        "HC_TERMINAL_ID".into(),
        "KIT_RS_AS_BASH=1".into(),
        format!("HOME={ps}/home"),
        format!("AGENTKIT_CONFIG={ps}/conf"),
        format!("AGENTKIT_SOURCES={ps}/kitsrc"),
        format!("TMPDIR={ps}/tmp"),
        format!("PATH={}:{path0}", s(&fb)),
        format!("KIT_RS={}", s(&c.kit_rs())),
    ];
    let (io, ie) = (t.join("init.out"), t.join("init.err"));
    let mut ok = true;
    let (tss, w1) = (s(&ts), format!("{ps}/work/w1"));
    for a in [vec!["init", tss.as_str()], vec!["add", "rule", "r2"], vec!["add", "--dir", w1.as_str(), "skill", "s2"]] {
        let mut v = vec![kit.clone()];
        v.extend(a.iter().map(|x| x.to_string()));
        ok = ok && run_in(c, &p, &benv, &v, None, &io, &ie) == 0;
    }
    if !ok {
        c.say(&(c.read(&io) + &c.read(&ie)));
        return c.fail_one("the state for kit run, open");
    }
    c.w(&p.join("conf/tabs/tb/tab.tsv"), "agent\t\nmade\t1\nitem\trule\tr1\ttab\nitem\tskill\t../../../elsewhere\ttab\n");
    c.w(&p.join("elsewhere/tl/tab.tsv"), "agent\t\nmade\t1\n");
    c.w(&p.join("tool.log"), "");
    for f in ls_a(&p.join("tmp")) {
        if f.strip_prefix("kit-codex.").is_some_and(|r| r.chars().count() >= 6) {
            rm_rf(&p.join("tmp").join(f));
        }
    }
    let _ = std::fs::rename(&p, &sr); // (as norm below)

    // the steps: "ENV;ENV|ARGS" (DRY=1: KIT_DRY_RUN; RC=n: the tool ends n; CD=dir: run there; RM=f: a file out; LINK=1: tabs/tl
    // a link; LOCK=1: another kit's sync.lock; NOC=1: no claude on PATH)
    let steps: Vec<String> = [
        "-|run",
        "RM=conf/machine.yaml|run|ag",
        "-|run|ag|--tool",
        "-|run|ag|--tool|vim",
        "-|run|../agents/ag",
        "-|run|nosuch",
        "DRY=1|run|ag",
        "DRY=1|run|ag|--tool|codex|--foo",
        "DRY=1|run|ag|--tool|omp",
        "-|run|ag|--x|y",
        "RC=3|run|ag|--tool|codex",
        "-|run|ag|--tool|omp",
        "-|run|plain",
        "-|run|badhdr",
        "-|run|evil",
        "-|run|glob",
        "KIT_LOCKED=1|run|plain|--tool|codex",
        "-|open",
        "-|open|vim",
        "-|open|claude|--agent",
        "-|open|claude|--tab|.x",
        "A65",
        "-|open|claude|--tab-env|1X",
        "-|open|claude|--tab-env|NOPE_UNSET",
        "-|open|claude|--agent|../a",
        "-|open|claude",
        "DRY=1|open|codex|--agent|ag|--|-x",
        "-|open|claude|--tab|t1|--agent|ag|--|--resume|z",
        "TABID=t1|open|claude|--tab-env|TABID",
        "-|open|codex|--tab|t1",
        "-|open|omp|--tab|t2|--agent|ag",
        "CD=work/w1|open|claude|--tab|t3|--agent|ag",
        "-|open|claude|--tab|t4|--agent|nosuch",
        "LINK=1|open|claude|--tab|tl",
        "DRY=1|open|omp|--tab|t5|--agent|ag",
        "-|open|claude|--tab|t6|--agent|evil",
        "-|open|claude|--tab|tb",
        "NOC=1|open|claude|--tab|t7",
        "LOCK=1|open|codex",
    ]
    .iter()
    .map(|x| if *x == "A65" { format!("-|open|claude|--tab|{}", "a".repeat(65)) } else { x.to_string() })
    .collect();
    // (env -i: kit's own KIT_* of tests/lib.sh (KIT_PS_RS=off: lib.sh exports it, the tool logs it), a PATH of the system's; KIT_RS_AS_BASH as tests/run.sh sets it here)
    let kenv = vec!["KIT_RS_AS_BASH=1".to_string(), "KIT_TAB_PARENTS=0".into(), "KIT_TRANSCRIPT_CHECK=0".into(), format!("KIT_PROC_TOP={pid}"), "KIT_PUSH_AUTO=0".into(), "KIT_PS_RS=off".into()];
    let u0 = c.run("id", &["-un"]).text().to_string();
    let r = R { c, t: t.clone(), p, sr: sr.clone(), fb, noc, sysp: format!("{}:/usr/local/bin:/usr/bin:/bin", s(&t.join("stubhc"))), kenv, u0 };
    let (mut nd, mut nf, mut fall_all) = (0, 0, String::new());
    let mut per: Vec<(String, String, String)> = vec![Default::default()];
    for (i, st) in steps.iter().enumerate() {
        let i = i + 1;
        let mut a: Vec<String> = st.split('|').map(String::from).collect();
        let e = a.remove(0);
        let yb = g.next("step");
        r.runk(&e, &a);
        let fall = c.read(&t.join("fall"));
        if !fall.is_empty() {
            nf += 1;
        }
        fall_all += &fall;
        let yr = r.rpack(&g);
        if yb != yr {
            nd += 1;
            c.say(&format!("  step {i} differs ({st}): bash | kit-rs\n{}", first_diff(&yb, &yr)));
        }
        per.push((c.read(&t.join("o.r")), c.read(&t.join("e.r")), c.read(&t.join("c.r"))));
        let sx = t.join("s.r");
        for x in e.split(';') {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match k {
                "RM" => {
                    if sr.join(v).exists() {
                        let _ = std::fs::copy(sr.join(v), sx.join(v));
                    }
                }
                "LINK" => {
                    let _ = std::fs::remove_file(sx.join("conf/tabs/tl"));
                }
                "LOCK" => {
                    let _ = std::fs::remove_dir(sx.join("conf/sync.lock"));
                }
                _ => {}
            }
        }
        rm_rf(&sr);
        let _ = std::fs::rename(&sx, &sr);
    }
    let mut kinds: Vec<String> = fall_all.lines().map(|l| l.split('\t').next().unwrap_or("").to_string()).collect();
    kinds.sort();
    let mut counts: Vec<(String, usize)> = vec![];
    for k in kinds {
        match counts.last_mut() {
            Some((x, n)) if *x == k => *n += 1,
            _ => counts.push((k, 1)),
        }
    }
    let n = steps.len();
    c.say(&format!(
        "kit-rs run, open: {n} steps against bash's (read), {nd} differ; not taken: {nf} ({})",
        counts.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
    ));
    c.check(&format!("kit run, open: kit-rs the bytes bash leaves (out, err, exit, the state, what the tool got; {n} steps, {nd} differ)"), nd == 0, &[]);
    let commit = c.run(&rs, &["--commit"]).text().to_string();
    c.check(
        "kit-rs did them itself (a name with a wildcard, --tab-env of an unset variable, no claude on PATH too)",
        nf == 0 && commit == rev,
        &[&fall_all, &commit, &rev],
    );
    let tl = c.read(&sr.join("tool.log"));
    let tmp = sr.join("tmp");
    c.check(
        "kit run by kit-rs: Claude got the agent's prompt, rules, skills (no Python caches, not group-writable), MCP, plugins, limits; the folder gone after",
        has_line(&tl, "arg: --append-system-prompt-file")
            && tl.lines().any(|l| l.starts_with("You are ag"))
            && has_line(&tl, "-rw-r--r-- ./.claude/skills/s1/run.py")
            && !tl.contains("x.pyc")
            && !tl.contains("a.pyc")
            && has_line(&tl, "arg: --disallowedTools")
            && has_line(&tl, "kit-pid PPID")
            && !tmp.join("kit-run.dead1").exists()
            && tmp.join("kit-run.live1").is_dir()
            && std::fs::symlink_metadata(tmp.join("kit-run.link1")).is_ok_and(|m| m.file_type().is_symlink()),
        &[&tl.lines().filter(|l| l.contains("run.py") || l.contains("kit-pid") || l.starts_with("== ")).take(12).collect::<Vec<_>>().join("\n"), &ls_a(&tmp).join(" ")],
    );
    c.check("kit run: the tool's exit code is kit's", per[11].2.trim_end() == "3", &[&per[11].2]);
    let t1 = c.read(&sr.join("conf/tabs/t1/tab.tsv"));
    c.check(
        "kit open --tab by kit-rs: the tool in kit's own process (the tab's pid), KIT_TAB, the tab's copies; a skill the folder has: hidden",
        has_line(&tl, "KIT_TAB=t1") && has_line(&t1, "pid\tPID") && has_line(&t1, "item\tskill\ts1\tagent") && sr.join("conf/tabs/t3/hidden/s2").is_dir() && !sr.join("conf/tabs/t3/.claude/skills/s2").exists(),
        &[&t1],
    );
    let el = sr.join("elsewhere/tl/tab.tsv");
    c.check(
        "kit run, open: a name out of its folder, a tab folder that is a link: refused, nothing outside written or taken",
        [5, 15, 36, 37].iter().all(|&x| per[x].1.contains("名字不能是空的"))
            && per[34].1.contains("是連結")
            && el.is_file()
            && c.read(&el).trim_end_matches('\n') == "agent\t\nmade\t1"
            && sr.join("elsewhere").is_dir(),
        &[&[5, 15, 34, 36, 37].iter().map(|&x| format!("e.{x}: {}", per[x].1.chars().take(300).collect::<String>())).collect::<Vec<_>>().join("\n")],
    );
}
