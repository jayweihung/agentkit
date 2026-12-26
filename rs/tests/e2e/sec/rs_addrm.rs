//! kit init, kit add, kit rm by kit-rs (tests/sh/rs-addrm.sh; #291) leave the very bytes bash leaves. Each step run (a fake
//! kit-rs in front logs its exit code: 4, a part of kit sync that crashed) on a copy of
//! the state: its stdout, stderr, exit code and the whole state folder (kit's own, the sources, the home the tools read; gtree's
//! sha256s, state.tsv's times aside, the kit pending questions left out) against bash's, kept in tests/gold/rs-addrm (lib.sh's
//! gold, #357). The next step goes on from kit-rs's state (its pending taken out).
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

struct A<'a> {
    c: &'a Ctx,
    t: PathBuf,
    p: PathBuf,
    sr: PathBuf,
    f: PathBuf,
    fb: PathBuf,
    hb: PathBuf,
    path: String,
    pid: String,
}

fn script(c: &Ctx, p: &Path, body: &str) {
    c.w(p, body);
    chmod(p, 0o755);
}

/// lines of X
fn has_line(x: &str, l: &str) -> bool {
    x.lines().any(|y| y == l)
}
fn has_start(x: &str, l: &str) -> bool {
    x.lines().any(|y| y.starts_with(l))
}

/// state.tsv's times (when each file was written): ver and dir:…:ver's third field "a b c" as "a T c"
fn st_times(c: &Ctx, f: &Path) {
    if !f.is_file() {
        return;
    }
    let x = c.read(f);
    let mut o = String::new();
    for l in x.split_inclusive('\n') {
        let l = l.strip_suffix('\n').unwrap_or(l);
        let mut v: Vec<String> = l.split('\t').map(String::from).collect();
        if v[0] == "ver" || (v[0].starts_with("dir:") && v[0].ends_with(":ver") && v[0].len() >= 8) {
            while v.len() < 3 {
                v.push(String::new());
            }
            let a: Vec<&str> = v[2].split_whitespace().collect();
            v[2] = format!("{} T {}", a.first().unwrap_or(&""), a.get(2).unwrap_or(&""));
        }
        o += &v.join("\t");
        o.push('\n');
    }
    c.w(f, o);
}

/// find D -name pending -prune -exec rm -rf {} +
fn rm_pending(d: &Path) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_name() == "pending" {
            rm_rf(&p);
        } else if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
            rm_pending(&p);
        }
    }
}

impl A<'_> {
    /// one step on a copy of SR at P (MODE r: kit-rs), its out, err, code in T/o.r, e.r, c.r, its state T/s.r
    fn runk(&self, e: &str, args: &[String]) {
        let (c, p) = (self.c, &self.p);
        let ev: Vec<&str> = if e == "-" { vec![] } else { e.split(';').collect() };
        rm_rf(p);
        cp_r(&self.sr, p);
        let mut cd = self.t.clone();
        let mut path = format!("{}:{}:{}", s(&self.f), s(&self.fb), self.path);
        let ps = s(p);
        for x in &ev {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match (k, v) {
                ("RM", f) => {
                    let _ = std::fs::remove_file(p.join(f));
                }
                ("CD", d) => cd = p.join(d),
                ("HC", _) => path = format!("{}:{path}", s(&self.hb)),
                ("DEPS", _) => {
                    let _ = std::fs::create_dir_all(p.join("conf/mcp-deps/m1"));
                }
                ("PLACED", _) => {
                    c.w(&p.join("work/w2/.agentkit"), "agent:ag\nrule:r2\n");
                    let d = p.join("conf/dirs");
                    c.w(&d, c.read(&d) + &format!("{ps}/work/w2\n"));
                }
                ("TAB", "1") => c.w(&p.join("conf/tabs/t1/tab.tsv"), format!("tool\tclaude\ndir\t{ps}/work/w1\n")),
                ("TAB", "2") => c.w(&p.join("conf/tabs/t2/tab.tsv"), format!("tool\tcodex\ndir\t{ps}/work/w2\nitem\trule\tr2\tagent\n")),
                ("TAB", "3") => c.w(&p.join("conf/tabs/t3/tab.tsv"), "tool\tclaude\ndir\twork\n"),
                ("TAB", "5") => c.w(&p.join("conf/tabs/t5/tab.tsv"), "tool\tclaude\n"),
                ("TAB", "4") => ln_s(p.join("conf/tabs/t1"), &p.join("conf/tabs/t4")),
                ("LINK", "f") => ln_s(p.join("home/victim.txt"), &p.join("work/w3/.agentkit")),
                ("LINK", "d") => ln_s(p.join("home/made.txt"), &p.join("work/w3/.agentkit")),
                ("LINK", "dir") => {
                    let _ = std::fs::create_dir(p.join("work/w3/.agentkit"));
                }
                _ => {}
            }
        }
        let mut env: Vec<String> = vec!["-u".into(), "KIT_TAB".into(), "-u".into(), "HC_TERMINAL_ID".into()];
        env.extend(ev.iter().filter(|x| !["RM=", "CD=", "HC=", "PLACED=", "DEPS=", "SNAP=", "LINK=", "TAB="].iter().any(|k| x.starts_with(k))).map(|x| x.to_string()));
        env.extend([
            "KIT_RS_AS_BASH=1".to_string(), // (tests/run.sh's for this section)
            format!("HC_P={ps}"),
            format!("HC_FP={}", self.pid),
            format!("HOME={ps}/home"),
            format!("AGENTKIT_CONFIG={ps}/conf"),
            format!("AGENTKIT_SOURCES={ps}/kitsrc"),
            format!("PATH={path}"),
            format!("KIT_RS={}", s(&self.f.join("kit-rs"))),
        ]);
        let mut a = vec![s(&c.kit_sh())];
        a.extend(args.iter().cloned());
        let t = &self.t;
        let rc = run_in(c, &cd, &env, &a, None, &t.join("o.r"), &t.join("e.r"));
        c.w(&t.join("c.r"), format!("{rc}\n"));
        if ev.iter().any(|x| x.starts_with("LINK=")) {
            rm_rf(&p.join("work/w3/.agentkit"));
        }
        st_times(c, &p.join("conf/state.tsv"));
        rm_rf(&t.join("s.r"));
        let _ = std::fs::rename(p, t.join("s.r"));
    }
    /// runk, then its out, err, code and state (gtree; the kit pending questions left out), trailing newlines off as $( ) does
    fn side(&self, g: &Gold, e: &str, args: &[String]) -> Vec<u8> {
        self.runk(e, args);
        let t = &self.t;
        let mut o = Vec::new();
        for x in ["o", "e", "c"] {
            o.extend(format!("== {x}\n").into_bytes());
            o.extend(bytes(&t.join(format!("{x}.r"))));
        }
        o.extend(b"== state\n");
        for l in g.tree(&t.join("s.r")).lines() {
            let (k, rest) = l.split_at(l.len().min(2));
            let name = rest.split(' ').next().unwrap_or("");
            let pend = k.len() == 2 && k.as_bytes()[0].is_ascii_lowercase() && k.as_bytes()[1] == b' ' && (name == "pending" || name.starts_with("pending/") || name.ends_with("/pending") || name.contains("/pending/"));
            if !pend {
                o.extend(format!("{l}\n").into_bytes());
            }
        }
        trim_nl(o)
    }
}

fn trim_nl(mut x: Vec<u8>) -> Vec<u8> {
    while x.last() == Some(&b'\n') {
        x.pop();
    }
    x
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("kit init, add, rm by kit-rs against bash's kept output: Linux's");
    }
    umask022();
    let mut g = Gold::new(c, "rs-addrm");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-addrm");
    }
    let t = c.dir();
    let pid = std::process::id().to_string(); // (HC_FP: what hc was asked and relaunch.tsv; KIT_PROC_TOP is this pid too, as lib.sh's $$)
    g.add("PID", &pid);
    let syspath = c.run("printenv", &["PATH"]).text().to_string();
    let u = A { c, p: t.join("astate"), sr: t.join("asr"), f: t.join("afake"), fb: t.join("abin"), hb: t.join("ahc"), path: syspath, pid: pid.clone(), t: t.clone() };
    let (rsx, ps) = (t.join("rs-exit"), s(&u.p));
    let _ = std::fs::create_dir_all(&u.fb);
    c.w(&rsx, "");
    // the fakes: kit-rs that logs its exit code; Herdr's hc with three agents (a Claude in work/w1, an omp, a Codex)
    script(c, &u.f.join("kit-rs"), &format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1 $2\" >> \"{}\"\nexit $s\n", s(&c.kit_rs()), s(&rsx)));
    script(
        c,
        &u.hb.join("hc"),
        r#"#!/bin/sh
case "$1 $2" in
  "ls --json") echo '{"terminals": [{"address": "t1", "agent": "claude", "state": "live", "status": "idle"}, {"address": "t2", "agent": "omp", "state": "live"}, {"address": "t3", "agent": "codex", "state": "live"}, {"address": "t4", "agent": "", "state": "live"}, {"address": "h/t5", "agent": "claude", "state": "live"}]}';;
  "get t1") printf '{"pid": 999999, "foreground": {"pid": %s, "cwd": "%s/work/w1"}}\n' "$HC_FP" "$HC_P";;
  get*) echo '{"pid": 999997, "cwd": "/elsewhere"}';;
  "send --help") echo "usage: hc send [--queue] [--key K] [--ttl S]";;
  send*) echo "$*" >> "$HC_P/hc.log"; echo '{"queued":true}';;
  *) exit 1;;
esac
"#,
    );
    // the state: two sources, a home with Claude's folder (no machine.yaml yet: kit init makes it)
    let s0 = t.join("astate0");
    let (ts, pl) = (s0.join("src/team"), s0.join("src/plain"));
    for d in ["rules", "skills/s1", "skills/s2", "mcp", "agents", "plugins/p1/.claude-plugin"] {
        let _ = std::fs::create_dir_all(ts.join(d));
    }
    for d in ["src/plain/rules", "conf", "home/.claude", "home/.codex", "home/.omp/agent", "work/w1/sub", "work/w2", "work/w3"] {
        let _ = std::fs::create_dir_all(s0.join(d));
    }
    for r in ["r1", "r2", "r3"] {
        c.w(&ts.join(format!("rules/{r}.md")), format!("{r}\n"));
    }
    c.w(&ts.join("mcp/m2.yaml"), "command: node\n");
    c.w(&pl.join("rules/pr.md"), "pr\n");
    for i in 1..=3 {
        c.w(&ts.join(format!("skills/s{i}/SKILL.md")), format!("---\nname: s{i}\ndescription: d{i}\n---\nbody\n"));
    }
    c.w(&ts.join("mcp/m1.yaml"), "command: node\nargs: [m.js]\n");
    c.w(&ts.join("plugins/p1/.claude-plugin/plugin.json"), "{\"name\": \"p1\"}\n");
    c.w(&ts.join("agents/ag.md"), "---\nname: ag\nrules: [r1]\nskills: [s1]\n---\nbody\n");
    c.w(&ts.join("kit.yaml"), "name: team\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\nrecommended:\n  rules: [r2]\n  skills: [s1]\n");
    c.w(&pl.join("kit.yaml"), "name: plain\nrecommended:\n  rules: [pr, r2]\n");
    c.w(&s0.join("appr/as"), "a@b ssh-ed25519 AAAA\n"); // (kit init --approvals: a folder for the approvals, no approved.txt yet)
    c.w(&s0.join("home/victim.txt"), "v\n"); // (no kit add NAME, no .agentkit that is a link reaches it)
    cp_r(&s0, &u.sr);

    // the steps: "ENV;ENV|ARGS" (CD=dir: run there, in the state; RM=f: a file of the state taken out)
    let p = &ps;
    let steps: Vec<String> = [
        "-|init".to_string(),
        format!("-|init|{p}/nosuch"),
        "-|init|https://u:tok@example.com/x.git".into(),
        format!("-|init|HTTPS://tok@example.com/x.git|{p}/src/team"),
        format!("-|init|{p}/src/team|--approvals|x"),
        format!("-|init|{p}/src/team|--signers"),
        "-|init|--approvals|--signers|x".into(),
        format!("-|init|{p}/src/team|--approvals|{p}/appr|--signers|{p}/nosuch/as"),
        format!("-|init|{p}/src/team|--approvals|{p}/nosuch|--signers|{p}/appr/as"),
        format!("-|init|{p}/src/team|--approvals|{p}/appr|--signers|{p}/appr/as"),
        "CD=src|init|team|--signers|../appr//as/|--approvals|../appr/.".into(),
        format!("-|init|{p}/src/team|{p}/src/plain"),
        format!("QUIET=1|init|{p}/src/plain"),
        "CD=src|init|team|./plain".into(),
        format!("-|init|{p}/src/team"),
        "TAB=2|add|--tab|t2|plugin|p1".into(),
        "-|add".into(),
        "-|add|rule".into(),
        "-|add|bogus|x".into(),
        "-|add|rule skill|x".into(),
        "-|add|rule|nosuch".into(),
        "RM=conf/machine.yaml|add|rule|r1".into(),
        "-|add|rule|r2".into(),
        "-|add|skill|s2|--json".into(),
        "-|add|mcp|m1".into(),
        "-|add|--json|mcp|m1|--no-tell".into(),
        "-|add|rule|../r1".into(),
        "-|add|rule|r1|../../../home/victim".into(),
        "-|add|mcp|..\\..\\x|--json".into(),
        "-|add|rule||r1".into(),
        "QUIET=1|add|rule|r1|r2".into(),
        "-|add|plugin|p1".into(),
        "-|add|--dir".into(),
        format!("-|add|--dir|{p}/work/w1|rule|r2"),
        format!("-|add|--dir|{p}/work/w1|rule|r2"),
        format!("-|add|--dir|{p}/work/w1|rule|r1|r2"),
        format!("-|add|--dir|{p}/work/w1|plugin|p1"),
        format!("-|add|--dir|{p}/work/w1/sub|skill|s2|--json"),
        format!("-|add|--dir|{p}/nosuch|rule|r1"),
        format!("-|add|--dir|{p}/home|rule|r1"),
        format!("-|add|--dir|{p}|rule|r1"),
        "-|add|--dir||rule|r2|r1".into(),
        format!("LINK=f|add|--dir|{p}/work/w3|rule|r1"),
        format!("LINK=d|add|--dir|{p}/work/w3|rule|r1|--json"),
        format!("LINK=dir|add|--dir|{p}/work/w3|rule|r1"),
        format!("LINK=f|rm|--dir|{p}/work/w3|rule|r1"),
        "-|add|--tab".into(),
        "-|add|--tab|t1|rule|r1".into(),
        "TAB=1|add|--tab|t1|rule|r3".into(),
        "-|add|--tab|t1|rule|r3".into(),
        "-|add|--tab|t1|rule|r2|--json".into(),
        "-|add|--tab|t1|skill|s3".into(),
        "-|add|--tab|t1|plugin|p1".into(),
        "QUIET=1|add|--tab|t1|mcp|m2".into(),
        "-|add|--tab|t1|rule|nosuch|--json".into(),
        "-|add|--tab|t1|rule|r1|r2".into(),
        "-|add|--tab|.t1|rule|r3".into(),
        "-|add|--tab|t1|rule|a..b".into(),
        "-|add|--tab|t9|rule|r3".into(),
        "-|add|--tab||rule|r2".into(),
        "TAB=3|add|--tab|t3|rule|r3".into(),
        "TAB=4|add|--tab|t4|rule|r3".into(),
        format!("PLACED=1|add|--dir|{p}/work/w2|rule|r1"),
        "HC=1|add|mcp|m2".into(),
        "HC=1|add|rule|r3".into(),
        format!("HC=1|add|--dir|{p}/work/w1|mcp|m1|--json"),
        "HC=1;TELL_TIER=now|add|rule|r1".into(),
        "DEPS=1;SNAP=1|add|skill|s3".into(),
        "-|rm".into(),
        "-|rm|rule".into(),
        "-|rm|rule|r1".into(),
        "-|rm|skill|s2".into(),
        "-|remove|skill|s3|--json".into(),
        "-|rm|skill|nosuch".into(),
        "-|rm|mcp|m1".into(),
        "-|rm|mcp|m1".into(),
        "-|rm|mcp|m1|--json".into(),
        format!("-|rm|--dir|{p}/work/w1|mcp|m1"),
        format!("-|rm|--dir|{p}/work/w1|mcp|m1"),
        "HC=1|rm|rule|r3".into(),
        "HC=1|rm|plugin|p1|--json".into(),
        format!("HC=1;QUIET=1|rm|--dir|{p}/work/w1|rule|r2"),
        format!("-|rm|--dir|{p}/work/w1/sub|plugin|p1"),
        format!("-|rm|--dir|{p}/work/w1|skill|s2"),
        "-|rm|--tab|t1|rule|r1".into(),
        "-|rm|--tab|t1|rule|r3".into(),
        "-|rm|--tab|t1|skill|s3|--json".into(),
        "-|rm|--tab|t1|mcp|m2".into(),
        "-|rm|--tab|t2|plugin|p1".into(),
        "QUIET=1|rm|--tab|t1|rule|r3".into(),
        "-|rm|rule skill|x".into(),
        "RM=conf/machine.yaml|rm|rule|r2".into(),
    ]
    .into();
    let n = steps.len();
    let (mut nd, mut codes, mut bad) = (0, String::new(), String::new());
    let (sr, snap) = (&u.sr, t.join("snap"));
    for (i, st) in steps.iter().enumerate() {
        let i = i + 1;
        let mut a: Vec<String> = st.split('|').map(String::from).collect();
        let e = a.remove(0);
        let yr = u.side(&g, &e, &a);
        codes += &format!("{} {st}\n", c.read(&t.join("c.r")).trim_end());
        let mut yb = trim_nl(g.next("step"));
        g.got(&[trim_nl(yr.clone()), b"\n".to_vec()].concat());
        if st == "TAB=3|add|--tab|t3|rule|r3" {
            yb = yr.clone(); // (a tab's folder not a whole path: kit-rs's own words, checked below; bash's cd read it from where kit ran)
        }
        if c.read(&t.join("o.r")).contains("\"code\": \"bad_name\"") {
            bad += &format!("{st}\n");
        }
        if yb != yr {
            nd += 1;
            c.say(&format!("  step {i} differs ({st}): bash | kit-rs\n{}", first_diff(&yb, &yr)));
        }
        // (the next step goes on from kit-rs's state, the same as bash's but for its kit pending questions: those taken out)
        let sr_ = t.join("s.r");
        rm_pending(&sr_);
        for x in e.split(';') {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match k {
                "TAB" if v == "3" || v == "4" => rm_rf(&sr_.join(format!("conf/tabs/t{v}"))),
                "RM" => {
                    if sr.join(v).exists() {
                        let _ = std::fs::copy(sr.join(v), sr_.join(v));
                    }
                }
                "DEPS" => rm_rf(&sr_.join("conf/mcp-deps")),
                "PLACED" => {
                    rm_rf(&sr_.join("work/w2"));
                    let _ = std::fs::create_dir(sr_.join("work/w2"));
                    let _ = std::fs::copy(sr.join("conf/dirs"), sr_.join("conf/dirs"));
                }
                _ => {}
            }
        }
        rm_rf(sr);
        let _ = std::fs::rename(&sr_, sr);
        if e.split(';').any(|x| x == "SNAP=1") {
            cp_r(sr, &snap); // (what kit add left, for the checks below)
        }
    }
    let rx = c.read(&rsx);
    c.say(&format!("kit-rs init, add, rm: {n} steps against bash, {nd} differ"));
    c.check(&format!("kit init, add, rm: kit-rs the bytes bash leaves (out, err, exit, the state and the home; {n} steps, {nd} differ)"), nd == 0, &[]);
    c.check(
        "kit init, add, rm (--approvals not a folder, kit place's folder, a kind with a blank too): none of kit sync's parts crashed (4)",
        !rx.lines().any(|l| l.starts_with("4 ")),
        &[&rx],
    );
    // kit add --tab, the tab's folder not kept or not a whole path: kit-rs's own (not bash's, whose cd "" or cd work read the
    // folder kit runs in), the values written here
    c.w(&rsx, "");
    let v = |x: &[&str]| x.iter().map(|y| y.to_string()).collect::<Vec<_>>();
    let rd = |x: &str| c.read(&t.join(x));
    u.runk("TAB=5", &v(&["add", "--tab", "t5", "rule", "r3"]));
    c.check(
        "kit add --tab, no folder kept for the tab: kit-rs adds it (only the account below it)",
        rd("c.r") == "0\n" && rd("o.r").contains("rule:r3 加到分頁 t5") && t.join("s.r/conf/tabs/t5/rules/r3.md").is_file() && has_line(&rd("s.r/conf/tabs/t5/tab.tsv"), "item\trule\tr3\ttab"),
        &[&rd("o.r"), &rd("e.r")],
    );
    u.runk("TAB=5", &v(&["add", "--tab", "t5", "rule", "r1"]));
    c.check("kit add --tab, no folder kept, the account has it: said so, exit 1", rd("c.r") == "1\n" && rd("e.r").contains("整個帳號已經有 rule:r1"), &[&rd("e.r")]);
    u.runk("TAB=3", &v(&["add", "--tab", "t3", "rule", "r3", "--json"]));
    c.check(
        "kit add --tab, the tab's folder not a whole path: said, exit 1, nothing written",
        rd("c.r") == "1\n"
            && rd("e.r").contains("分頁 t3 記的資料夾不是完整路徑：work")
            && rd("o.r").contains("\"code\": \"error\"")
            && !t.join("s.r/conf/tabs/t3/rules").exists()
            && rd("s.r/conf/tabs/t3/tab.tsv").trim_end_matches('\n') == "tool\tclaude\ndir\twork",
        &[&rd("o.r"), &rd("e.r")],
    );
    let rx = c.read(&rsx);
    c.check("kit add --tab, a tab's folder not kept or not a whole path: never 3", !rx.lines().any(|l| l.starts_with("3 ")), &[&rx]);
    let srd = |x: &str| c.read(&sr.join(x));
    let snd = |x: &str| c.read(&snap.join(x));
    c.check(
        "kit init by kit-rs: the source, its rule in CLAUDE.md, all seen",
        has_line(&srd("conf/machine.yaml"), &format!("  - {ps}/src/team")) && srd("home/.claude/CLAUDE.md").contains("r1.md") && has_line(&srd("conf/state.tsv"), "seen\tagent:ag\t1"),
        &[&srd("conf/machine.yaml")],
    );
    let ak: Vec<String> = snd("work/w1/.agentkit").lines().filter(|l| !l.starts_with('#')).map(String::from).collect();
    c.check(
        "kit add by kit-rs: the account's (machine.yaml), a folder's (.agentkit, the list of folders)",
        has_line(&snd("conf/machine.yaml"), "added: [rule:r2, skill:s1, skill:s2, mcp:m1, rule:r1, plugin:p1, mcp:m2, rule:r3, skill:s3]")
            && ak.join(" ") == "rule:r2 plugin:p1 skill:s2 mcp:m1"
            && snd("conf/dirs").trim_end_matches('\n') == format!("{ps}/work/w1"),
        &[&snd("conf/machine.yaml"), &snd("work/w1/.agentkit"), &snd("conf/dirs")],
    );
    c.check(
        "kit add by kit-rs: the open agents told (hc send), relaunch.tsv",
        has_line(&snd("hc.log"), "send --json --queue --key reload t2 /reload-plugins")
            && has_start(&snd("hc.log"), "send --json --queue --key reload:kit 剛把規則 r3 加到整個帳號")
            && has_line(&snd("conf/relaunch.tsv"), &format!("t1\tclaude\tMCP\t{pid}")),
        &[&snd("hc.log"), &snd("conf/relaunch.tsv")],
    );
    c.check(
        "kit rm by kit-rs: the account's (machine.yaml's removed), the folder's (its .agentkit and the list gone, nothing left)",
        has_start(&srd("conf/machine.yaml"), "removed: [skill:s2, skill:s3, mcp:m1, rule:r3, plugin:p1]") && !sr.join("work/w1/.agentkit").exists() && !sr.join("conf/dirs").exists(),
        &[&srd("conf/machine.yaml")],
    );
    c.check("kit rm by kit-rs: the open agents told what is gone", has_start(&srd("hc.log"), "send --json --queue --key reload:kit 剛從整個帳號拿掉規則 r3：之後不用再照它做 t1 "), &[&srd("hc.log")]);
    // ^1 -[|]add[|](rule|mcp)[|](.*[.][.]|[|])
    let out = codes.lines().filter(|l| {
        let Some(r) = l.strip_prefix("1 -|add|") else { return false };
        let Some(r) = r.strip_prefix("rule|").or_else(|| r.strip_prefix("mcp|")) else { return false };
        r.contains("..") || r.starts_with('|')
    }).count();
    c.check(
        "kit add rule|mcp NAME that reaches out of kit's store (/ \\ .. or empty): refused (bad_name, kit-rs's own), the file there not taken out",
        srd("home/victim.txt").trim_end_matches('\n') == "v" && out == 4 && has_start(&bad, "-|add|mcp|"),
        &[&codes, &bad],
    );
    c.check(
        "kit add --tab by kit-rs: the tab's copies and item lines (claude, codex), taken out by kit rm --tab",
        snap.join("conf/tabs/t1/rules/r3.md").is_file()
            && snap.join("conf/tabs/t1/.claude/skills/s3/SKILL.md").is_file()
            && snap.join("conf/tabs/t1/mcp/m2.yaml").is_file()
            && has_line(&snd("conf/tabs/t1/tab.tsv"), "item\trule\tr3\ttab")
            && !sr.join("conf/tabs/t1/rules/r3.md").exists()
            && !sr.join("conf/tabs/t2/plugins/p1").exists()
            && !has_start(&srd("conf/tabs/t1/tab.tsv"), "item\trule\tr3")
            && has_line(&srd("conf/tabs/t2/tab.tsv"), "item\trule\tr2\tagent"),
        &[&srd("conf/tabs/t1/tab.tsv"), &srd("conf/tabs/t2/tab.tsv")],
    );
    c.check(
        "kit add|rm --dir, .agentkit a link (to a file, to none) or a folder: refused, nothing written through it",
        srd("home/victim.txt").trim_end_matches('\n') == "v" && !sr.join("home/made.txt").exists() && codes.lines().filter(|l| l.starts_with("1 LINK=")).count() == 4,
        &[&codes],
    );
    // (#370) self_update_approvals／self_update_signers: kit add and kit rm write machine.yaml again and keep both lines as
    // they are (they once dropped them: self-update unsigned from then on); kit status --json names them
    let m = sr.join("conf/machine.yaml");
    let (sa, sg) = (format!("self_update_approvals: {ps}/appr"), format!("self_update_signers: {ps}/appr/as"));
    c.w(&m, c.read(&m) + &format!("{sa}\n{sg}\n"));
    let kept = |x: &str| has_line(x, &sa) && has_line(x, &sg);
    u.runk("-", &v(&["add", "rule", "r3"]));
    let (ac, am) = (rd("c.r"), rd("s.r/conf/machine.yaml"));
    rm_rf(sr);
    let _ = std::fs::rename(t.join("s.r"), sr);
    u.runk("-", &v(&["rm", "rule", "r3"]));
    let (rc, rm) = (rd("c.r"), rd("s.r/conf/machine.yaml"));
    c.check(
        "#370: kit add, then kit rm: machine.yaml written again, self_update_approvals and self_update_signers still there",
        ac == "0\n" && kept(&am) && has_start(&am, "added: [") && rc == "0\n" && kept(&rm) && has_start(&rm, "removed: [") && rm.contains("rule:r3"),
        &[&am, &rm, &rd("e.r")],
    );
    rm_rf(sr);
    let _ = std::fs::rename(t.join("s.r"), sr);
    u.runk("-", &v(&["status", "--json", "--fields", "approvals"]));
    let so = rd("o.r");
    c.check(
        "#370: kit status --json: self_update_approvals and self_update_signers, as machine.yaml has them",
        rd("c.r") == "0\n" && so.contains(&format!("\"self_update_approvals\": \"{ps}/appr\"")) && so.contains(&format!("\"self_update_signers\": \"{ps}/appr/as\"")),
        &[&so, &rd("e.r")],
    );
    // one of them written so kit cannot read it (quoted): not written again, said, exit 1 (never the line lost)
    let quoted = c.read(&m).replace(&sg, &format!("\"self_update_signers\": {ps}/appr/as"));
    c.w(&m, &quoted);
    u.runk("-", &v(&["add", "rule", "r3"]));
    c.check(
        "#370: kit add, self_update_signers quoted (not read): stopped, exit 1, machine.yaml as it was",
        rd("c.r") == "1\n" && rd("e.r").contains("self_update_signers 讀不出值") && rd("s.r/conf/machine.yaml") == quoted,
        &[&rd("e.r"), &rd("s.r/conf/machine.yaml")],
    );
    // (#1245) a tab kit open runs in itself (the Agents panel's): hc's program in front is kit open, there all along: with
    // that one's pid the restart took the old Claude for the new one, and /exit closed the whole tab
    #[cfg(unix)]
    {
        c.w(&m, "sources:\n  - ".to_string() + &format!("{ps}/src/team\n"));
        u.runk("-", &v(&["sync"])); // (what the steps before added, m2 too, out: adding it is news again)
        rm_rf(sr);
        let _ = std::fs::rename(t.join("s.r"), sr);
        let _ = std::fs::remove_file(sr.join("conf/relaunch.tsv"));
        let own = std::os::unix::process::parent_id();
        c.w(&sr.join("conf/tabs/t1/tab.tsv"), format!("tool\tclaude\nwaits\t1\npid\t{own}\n"));
        u.runk("HC=1", &v(&["add", "mcp", "m2"]));
        let rl = rd("s.r/conf/relaunch.tsv");
        c.check(
            "kit add: a Claude in a tab kit open runs in itself is listed to restart by its own pid, not kit open's (#1245)",
            rl.lines().any(|l| l == format!("t1\tclaude\tMCP\t{own}")),
            &[&rl, &rd("o.r"), &rd("e.r")],
        );
    }
}
