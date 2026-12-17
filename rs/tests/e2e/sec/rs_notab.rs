//! kit-rs with no tab in its environment (tests/sh/rs-notab.sh; #291): KIT_TAB, HC_TERMINAL_ID unset (ssh, cron, CI, sudo, su).
//! kit-rs finds a parent's tab itself (tab_of_parents: the nearest parent on a terminal with KIT_TAB or HC_TERMINAL_ID), none:
//! written as no tab. kit task say, new, stopcheck --json, kit pending add, done, kit event; kit pending and kit
//! note with the questions and cards on another machine (office.conf tasks=): forwarded by kit-rs over hc exec. A fake parent:
//! a shell on a terminal (script(1)'s pty) whose environment has the tab, kit-rs's not.
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

struct N<'a> {
    c: &'a Ctx,
    o: PathBuf,
}

/// a word for sh -c, quoted
fn sq(a: &str) -> String {
    format!("'{}'", a.replace('\'', "'\\''"))
}

impl N<'_> {
    fn res(&self, rc: i32) -> (String, String, i32) {
        let r = |x: &str| self.c.read(&self.o.with_extension(x)).trim_end_matches('\n').to_string();
        (r("out"), r("err"), rc)
    }
    /// ARGV with no tab anywhere above (its shell the top of kit's walk, KIT_PROC_TOP), in CWD: OUT ERR RC
    fn notab(&self, cwd: &Path, env: &[&str], argv: &[String]) -> (String, String, i32) {
        let mut e = vec!["-u".to_string(), "KIT_TAB".into(), "-u".into(), "HC_TERMINAL_ID".into()];
        e.extend(env.iter().map(|x| x.to_string()));
        let mut a = vec!["sh".to_string(), "-c".into(), "KIT_PROC_TOP=$$; export KIT_PROC_TOP; \"$@\"".into(), "sh".into()];
        a.extend(argv.iter().cloned());
        let rc = run_in(self.c, cwd, &e, &a, None, &self.o.with_extension("out"), &self.o.with_extension("err"));
        self.res(rc)
    }
    /// ARGV run by a shell on a terminal whose environment has KIT_TAB=TAB; ARGV's has no tab: OUT ERR RC
    fn onpty(&self, tab: &str, argv: &[String]) -> (String, String, i32) {
        let _ = std::fs::remove_file(self.o.with_extension("rc"));
        let d = self.c.dir();
        let sh = d.join("onpty.sh");
        let o = s(&self.o);
        // (macOS: ps shows no environment of the system's own /bin/sh; the bash on PATH is Homebrew's)
        let sh0 = if self.c.mac() { "bash" } else { "sh" };
        self.c.w(&sh, format!("#!/usr/bin/env {sh0}\nunset KIT_TAB; KIT_PROC_TOP=$$; export KIT_PROC_TOP; \"$@\" > \"{o}.out\" 2> \"{o}.err\"; echo $? > \"{o}.rc\"\n"));
        chmod(&sh, 0o755);
        let cmd = std::iter::once(s(&sh)).chain(argv.iter().cloned()).map(|x| sq(&x)).collect::<Vec<_>>().join(" ");
        let mut a: Vec<String> = vec!["-u".into(), "HC_TERMINAL_ID".into(), format!("KIT_TAB={tab}"), "script".into(), "-q".into()];
        if self.c.mac() {
            a.extend(["/dev/null".into(), sh0.into(), "-c".into(), cmd]);
        } else {
            a.extend(["-e".into(), "-c".into(), cmd, "/dev/null".into()]);
        }
        let n = d.join("pty.log");
        let mut b = vec!["env".to_string()];
        b.extend(a);
        run_in(self.c, &d, &[], &b, None, &n, &n);
        let rc = self.c.read(&self.o.with_extension("rc")).trim().parse().unwrap_or(-1);
        self.res(rc)
    }
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("a parent's tab (ps, a pty): not on Windows");
    }
    if c.run("sh", &["-c", "command -v script"]).rc != 0 {
        return c.skip("no script(1) here for a pty");
    }
    // (lib.sh's KIT_TAB_PARENTS=0: this section is the one that looks; kit-rs run straight)
    c.unenv("KIT_TAB_PARENTS");
    c.unenv("KIT_RS");
    // (kit-rs run straight: kit's folder its own)
    for k in ["KIT_RS_LIB", "KIT_LIB"] {
        c.unenv(k);
    }
    let t = c.dir();
    let (cf, hclog) = (t.join("conf"), t.join("hc.log"));
    // ---------- the state: a tab t7 (agent dev), a channel, a fake hc that logs (exec: the cards' machine answers) ----------
    c.env("AGENTKIT_CONFIG", &cf);
    let _ = std::fs::create_dir_all(cf.join("notes/tasks"));
    c.w(&cf.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    c.w(&cf.join("office.conf"), "machine=rsm\nchannel.ops.agents=dev\n");
    let hc = c.bin().join("hc");
    c.w(
        &hc,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$HCLOG\"\ncase \"$*\" in\n    exec*\"-- kit pending --json\") printf '{\"pending\": [{\"id\": \"qa\", \"what\": \"別台的題\", \"tab\": \"rsm/t7\"}, {\"id\": \"qb\", \"what\": \"別格的\", \"tab\": \"rsm/t8\"}]}\\n';;\n    exec*\"-- kit task page\") printf '5\\0371\\037doing\\037做一半\\037ops\\037\\037\\n';;\n    exec*\"-- kit pending sign-message \"*) printf '要簽的字';;\n    exec*) echo \"那台做好了\";;\n    *) exit 1;;\nesac\n",
    );
    chmod(&hc, 0o755);
    c.env("HCLOG", &hclog);
    c.w(&hclog, "");
    let n = N { c, o: t.join("o") };
    let rs = s(&c.kit_rs());
    let a = |x: &[&str]| -> Vec<String> { std::iter::once(rs.clone()).chain(x.iter().map(|y| y.to_string())).collect() };
    let tasks = cf.join("notes/tasks");
    // last N FIELDS : card N's last line, those fields (from-to) joined by |
    let last = |k: &str, from: usize, to: usize| {
        let x = c.read(&tasks.join(format!("{k}.tsv")));
        let l = x.lines().last().unwrap_or("").to_string();
        l.split('\t').skip(from - 1).take(to - from + 1).collect::<Vec<_>>().join("|")
    };
    let pend = cf.join("notes/pending");

    // ---------- a parent's tab: found ----------
    let (_, _, rc) = n.onpty("t7", &a(&["task", "new", "沒格開的", "--channel", "ops"]));
    let first = c.read(&tasks.join("1.tsv")).lines().next().unwrap_or("").split('\t').skip(1).take(3).collect::<Vec<_>>().join("|");
    c.check("task new, the tab only a parent has: done by kit-rs, written as t7 (dev)", rc == 0 && first == "new|dev|t7", &[&rc, &first]);
    let (_, _, rc) = n.onpty("t7", &a(&["task", "say", "1", "從父格說"]));
    c.check("task say, the tab only a parent has: t7 (dev)", rc == 0 && last("1", 2, 5) == "reply|dev|t7|從父格說", &[&rc, &last("1", 2, 5)]);
    let kit = s(&c.kit_sh());
    let (_, _, rc) = n.onpty("t7", &["env".into(), format!("KIT_RS={rs}"), kit, "task".into(), "say".into(), "1".into(), "經過".into(), "kit".into()]);
    c.check("task say through kit (the link to kit-rs, ctx.rs kit_sh): t7", rc == 0 && last("1", 2, 5) == "reply|dev|t7|經過 kit", &[&rc, &last("1", 2, 5)]);
    let mut v = vec!["env".to_string(), "KIT_TAB_PARENTS=0".into()];
    v.extend(a(&["task", "say", "1", "不找父格"]));
    let (_, _, rc) = n.onpty("t7", &v);
    c.check("task say, KIT_TAB_PARENTS=0: no tab", rc == 0 && last("1", 2, 5) == "reply|||不找父格", &[&rc, &last("1", 2, 5)]);
    let (o, e, rc) = n.onpty("t7", &a(&["pending", "add", "要你同意：沒選項", "--id", "q6"]));
    c.check("pending add with no --choice, the tab only a parent has: an agent's, refused (#467)", rc == 1 && !pend.join("q6").exists() && format!("{o}{e}").contains("站長按不了"), &[&rc, &o, &e]);
    let (_, _, rc) = n.onpty("t7", &a(&["pending", "add", "要你同意：沒格問", "--id", "q9", "--choice", "可以"]));
    let q9 = c.read(&pend.join("q9"));
    c.check("pending add, the tab only a parent has: kept with t7", rc == 0 && pend.join("q9").is_file() && q9.contains("t7"), &[&rc, &q9]);
    let (o, e, rc) = n.onpty("t7", &a(&["pending", "done", "q9"]));
    c.check("pending done, the tab only a parent has: taken out", rc == 0 && !pend.join("q9").exists() && format!("{o}{e}").contains("拿掉了：q9"), &[&rc, &o, &e]);

    // ---------- none found (ssh, cron, CI): no tab ----------
    let (_, _, rc) = n.notab(&t, &[], &a(&["task", "say", "1", "沒有格"]));
    c.check("task say, no tab anywhere: done, written with no tab", rc == 0 && last("1", 2, 5) == "reply|||沒有格", &[&rc, &last("1", 2, 5)]);
    let (_, _, rc) = n.notab(&t, &[], &a(&["task", "new", "遠端開的", "--channel", "ops"]));
    c.check("task new, no tab anywhere: done", rc == 0 && !c.read(&tasks.join("2.tsv")).is_empty(), &[&rc]);
    let (o, _, rc) = n.notab(&t, &[], &a(&["task", "stopcheck", "--json"]));
    c.check("task stopcheck --json, no tab anywhere: done (JSON)", rc == 0 && o.lines().any(|l| l.starts_with('{')), &[&rc, &o]);
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "add", "看一下", "--id", "q8", "--fyi"]));
    c.check("pending add, no tab anywhere: kept", rc == 0 && pend.join("q8").is_file(), &[&rc]);
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "done", "q8"]));
    c.check("pending done, no tab anywhere: taken out", rc == 0 && !pend.join("q8").exists(), &[&rc]);
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "add", "要你同意：腳本掛的", "--id", "q7"]));
    let q7 = c.read(&pend.join("q7"));
    c.check("pending add with no --choice, no tab anywhere (a script's): kept, its one choice 知道了 (#467)", rc == 0 && q7.lines().any(|l| l == "知道了"), &[&rc, &q7]);
    n.notab(&t, &[], &a(&["pending", "done", "q7"]));
    let (o, e, rc) = n.notab(&t, &[], &a(&["event", "ci", "abc1234", "pass"]));
    c.check("event, no tab anywhere: done", rc == 0, &[&rc, &o, &e]);

    // ---------- the questions on another machine (tasks=): kit-rs forwards pending add, done itself (pend_far) ----------
    c.w(&cf.join("office.conf"), "machine=rsm\ntasks=far\n");
    c.w(&hclog, "");
    let w = t.join("w");
    let _ = std::fs::create_dir_all(&w);
    let (o, _, rc) = n.notab(&w, &[], &a(&["pending", "add", "遠端問", "--id", "qf", "--pid", "1", "--in", "t3", "--page", "rel.html", "--page", "https://x.example/p", "--choice", "好"]));
    let fw = c.read(&hclog).trim_end_matches('\n').to_string();
    let far = |x: &str, tail: &str| x.starts_with("exec --on far ") && x.ends_with(tail) && !x.contains('\n');
    c.check(
        "pending add, tasks=far: sent there (--pid out, --in rsm/t3, a page here as rsm:<path>), its words printed",
        rc == 0 && o == "那台做好了" && !pend.join("qf").exists() && far(&fw, &format!("-- kit pending add 遠端問 --id qf --in rsm/t3 --page rsm:{}/rel.html --page https://x.example/p --choice 好", s(&w))),
        &[&rc, &o, &fw],
    );
    c.w(&hclog, "");
    let (o, _, rc) = n.notab(&t, &[], &a(&["pending", "done", "qf"]));
    let l = c.read(&hclog).trim_end_matches('\n').to_string();
    c.check("pending done, tasks=far, not kept here: sent there", rc == 0 && o == "那台做好了" && far(&l, "-- kit pending done qf"), &[&rc, &o, &l]);
    c.w(&hclog, "");
    c.w(&pend.join("qh"), "x\n");
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "done", "qh"]));
    let l = c.read(&hclog);
    c.check("pending done, tasks=far, one kept here: done here", rc == 0 && !pend.join("qh").exists() && !l.contains("-- kit pending done"), &[&rc, &l]);
    c.w(&hclog, "");
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "done", "../x"]));
    let l = c.read(&hclog);
    c.check("pending done, tasks=far, a name it would not read: its usage here, nothing sent", rc == 1 && l.is_empty(), &[&rc, &l]);
    c.w(&hclog, "");
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "add", "少值", "--id"]));
    let l = c.read(&hclog);
    c.check("pending add, tasks=far, --id with no value: its usage here, nothing sent", rc == 1 && l.is_empty(), &[&rc, &l]);
    for sub in ["notify", "answer qn 好", "undo"] {
        c.w(&hclog, "");
        let mut x = vec!["pending"];
        x.extend(sub.split(' '));
        x.push("qn");
        let (o, _, rc) = n.notab(&t, &[], &a(&x));
        let l = c.read(&hclog).trim_end_matches('\n').to_string();
        c.check(&format!("pending {sub}, tasks=far: sent there"), rc == 0 && o == "那台做好了" && far(&l, &format!("-- kit pending {sub} qn")), &[&rc, &o, &l]);
    }
    c.w(&hclog, "");
    let (o, _, rc) = n.notab(&t, &["KIT_ANSWER_FROM=phone"], &a(&["pending", "answer", "qn", "好", "--json"]));
    let l = c.read(&hclog).trim_end_matches('\n').to_string();
    c.check("pending answer, tasks=far, KIT_ANSWER_FROM: --from first, --json: its JSON printed", rc == 0 && o == "那台做好了" && far(&l, "-- kit pending answer --from phone qn 好 --json"), &[&rc, &o, &l]);
    c.w(&hclog, "");
    let (_, _, rc) = n.notab(&t, &[], &a(&["pending", "sign-message", "qn", "好"]));
    let ob = bytes(&n.o.with_extension("out"));
    c.check("pending sign-message, tasks=far: the message there, as it is (no new line added)", rc == 0 && ob == "要簽的字".as_bytes(), &[&rc, &String::from_utf8_lossy(&ob).into_owned()]);
    c.w(&pend.join(".answered/qu"), "x\n");
    c.w(&hclog, "");
    n.notab(&t, &[], &a(&["pending", "undo", "qu"]));
    let l = c.read(&hclog);
    c.check("pending undo, tasks=far, answered here: done here", !l.contains("-- kit pending undo"), &[&l]);

    // ---------- kit note with the cards on another machine: the card's note there, the page from there ----------
    let ap = c.home().join(".config/herdr-app/mods/agent-page");
    let _ = std::fs::create_dir_all(&ap);
    let tt = cf.join("tabs/t7/tab.tsv");
    c.w(&tt, c.read(&tt) + "task\t5\n");
    // (bash, not sleep: macOS, as above)
    let mut sp = std::process::Command::new("bash").args(["-c", "read x"]).env("KIT_TAB", "t7").stdin(std::process::Stdio::piped()).spawn().expect("bash");
    let spid = sp.id().to_string();
    c.w(&hclog, "");
    let (o, e, rc) = n.notab(&t, &[], &a(&["note", "--pid", &spid, "做到一半"]));
    let nf = c.read(&hclog);
    c.check(
        "note, tasks=far: written here, the tab's card (#5) gets it there",
        rc == 0 && format!("{o}{e}").contains("進度記下了") && c.read(&cf.join("notes").join(&spid)).contains("做到一半") && nf.lines().any(|l| l.ends_with("-- kit task say 5 --kind note --if-open -- 做到一半")),
        &[&rc, &o, &e, &nf],
    );
    let pj = ap.join("pages/t7/status.json");
    for _ in 0..50 {
        if c.read(&pj).contains("別台的題") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let j = c.read(&pj);
    c.check(
        "note, tasks=far: the page made in the background, waiting and doing from there",
        j.contains("\"waiting\": [{\"text\": \"別台的題\", \"cmd\": \"kit pending answer qa …\"}]") && j.contains("\"doing\": [{\"text\": \"做到一半\", \"project\": \"#ops\"}, {\"text\": \"#5 行動 1：做一半\", \"project\": \"#ops\"}]"),
        &[&j],
    );
    let _ = std::fs::remove_file(&pj);
    let (o, _, rc) = n.notab(&t, &[], &a(&["note", "--pid", &spid, "--page", "--json"]));
    c.check("note --page --json, tasks=far: written now", rc == 0 && o == format!("{{\"file\": \"{}\"}}", s(&pj)) && c.read(&pj).contains("別台的題"), &[&rc, &o]);
    c.w(&hclog, "");
    let (_, _, rc) = n.notab(&t, &[], &a(&["note", "--pid", &spid, "--task", "007", "換一張卡"]));
    let l = c.read(&hclog);
    c.check("note --task, tasks=far: not looked for here, sent there", rc == 0 && l.lines().any(|x| x.ends_with("-- kit task say 7 --kind note -- 換一張卡")), &[&rc, &l]);
    let _ = sp.kill();
    let _ = sp.wait();

    // ---------- kit list WORD: its usage, said by kit-rs ----------
    let (o, e, rc) = n.notab(&t, &[], &a(&["list", "bogus"]));
    c.check("list bogus: kit-rs says the usage, exit 1", rc == 1 && e == "kit: 用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]" && o.is_empty(), &[&rc, &o, &e]);
}
