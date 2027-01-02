//! (#1536) kit mcp-out: an emulator of its own and a worktree taken away, for a cell whose role has them, the same with Claude in it as
//! with GPT. emu-own is a fake that writes down how it was run; the main branch is that of a bare repo here.
use crate::ctx::Ctx;

const EMU: &str = r##"#!/bin/sh
echo "$* | ${HC_TERMINAL_ID-unset} ${ANDROID_ADB_SERVER_PORT-unset} ${SOME_API_KEY-unset} ${KIT_TAB-unset}" >> "$HOME/emu.log"
case "$1" in
    list) cat "$HOME/emu.list";;
    start) [ -f "$HOME/emu.full" ] && { echo "emu-own: 等了 0 分鐘還不能開：已經有 3 台在跑" >&2; exit 3; }; echo started;;
esac
"##;

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("not on Windows yet");
    }
    #[cfg(unix)]
    unix(t);
}
#[cfg(unix)]
fn unix(t: &mut Ctx) {
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::path::{Path, PathBuf};
    let team = t.team();
    for (n, more) in [("maker", ""), ("held", "tools:\n  deny: [Bash]\n"), ("other", ""), ("slip", ""), ("server-root", "")] {
        t.w(Path::new(&team).join(format!("agents/{n}.md")), format!("---\nname: {n}\ntitle: {n}\ndescription: x\n{more}---\nx\n"));
    }
    // (this test's own folder is in the one for temporary files, where GPT may write)
    let tmp = t.dir().join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    t.env("TMPDIR", &tmp);
    t.task_setup();
    t.hc_on();
    let home = std::fs::canonicalize(t.home()).unwrap();
    t.env("HOME", &home);
    let conf = PathBuf::from(t.getenv("AGENTKIT_CONFIG").unwrap());
    t.kit(&["init", &team]);
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB", "HC_SCOPE", "HC_PEER"] {
        t.unenv(k);
    }
    t.env("SOME_API_KEY", "LEAK");
    t.w(home.join("bin/emu-own"), EMU);
    std::fs::set_permissions(home.join("bin/emu-own"), std::fs::Permissions::from_mode(0o755)).unwrap();
    t.w(home.join("emu.list"), "[]\n");

    // the other side, a clone with a submodule, its worktrees in ~/src/wt
    let (far, src) = (home.join("far"), home.join("src"));
    for n in ["sub", "app"] {
        std::fs::create_dir_all(far.join(n)).unwrap();
        t.git(&far.join(n), &["init", "-q", "--bare", "-b", "main"]);
        std::fs::create_dir_all(src.join(n)).unwrap();
        t.git(&src.join(n), &["init", "-q", "-b", "main"]);
        t.git(&src.join(n), &["remote", "add", "ci", &far.join(n).display().to_string()]);
    }
    let app = src.join("app");
    let save = |t: &Ctx, d: &Path, m: &str| {
        t.git(d, &["add", "-A"]);
        t.git_commit(d, m);
        t.git(d, &["rev-parse", "HEAD"]).trim().to_string()
    };
    t.w(src.join("sub/s"), "1\n");
    save(t, &src.join("sub"), "sub");
    t.git(&src.join("sub"), &["push", "-q", "ci", "main"]);
    t.w(app.join("a"), "1\n");
    t.w(app.join(".gitignore"), "target/\n*.env\n");
    t.git(&app, &["-c", "protocol.file.allow=always", "submodule", "--quiet", "add", &far.join("sub").display().to_string(), "lib"]);
    save(t, &app, "one");
    t.git(&app, &["push", "-q", "ci", "main"]);
    std::fs::create_dir_all(src.join("wt")).unwrap();
    let tree = |t: &Ctx, n: &str| -> PathBuf {
        let w = src.join("wt").join(n);
        t.git(&app, &["worktree", "add", "-q", "-b", n, &w.display().to_string(), "ci/main"]);
        t.git(&w, &["-c", "protocol.file.allow=always", "submodule", "--quiet", "update", "--init"]);
        w
    };
    let was = t.read(conf.join("office.conf"));
    let office = format!("{was}\nmachine=hm\nsend.repo.app=push {} main\nfence.repos=~/src\nfence.work.maker=~/src/app, ~/src/wt\nfence.work.held=~/src/wt\nout.maker=emu, worktree\nout.held=emu, worktree\nout.slip=emu, worktre\nout.server-root=emu\n", far.join("app").display());
    t.w(conf.join("office.conf"), &office);
    let sid = "01a2cd68-437d-76b3-b166-ab1624318131";
    let own = |x: &str| home.join("cells").join(x);
    for (x, role) in [("c1", "maker"), ("g1", "other"), ("h1", "held"), ("n1", "other"), ("s1", "slip"), ("r1", "server-root")] {
        std::fs::create_dir_all(own(x)).unwrap();
        t.w(conf.join(format!("tabs/{x}/tab.tsv")), format!("agent\t{role}\ntool\tclaude\ndir\t{}\n", own(x).display()));
    }
    // (g1: GPT in a maker's cell, whose own tab.tsv says another role)
    t.w(conf.join("ctx/gpt-swap/g1"), format!("in\tclaude\tcodex\t{sid}\t1\tabc\tmaker\t{}\twhy\n", own("g1").display()));
    let list = |t: &Ctx, x: &str| t.kit_in("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{}}\n", &["mcp-out", x]).text().to_string();
    let call = |t: &Ctx, x: &str, n: &str, a: &str| t.kit_in(&format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{n}\",\"arguments\":{a}}}}}\n"), &["mcp-out", x]).text().to_string();
    let end = |t: &Ctx, x: &str, w: &Path| call(t, x, "worktree_remove", &format!("{{\"path\":\"{}\"}}", w.display()));
    let ran = |t: &Ctx| t.read(home.join("emu.log"));

    let l = ["c1", "g1"].map(|x| list(t, x));
    t.check("mcp-out: the same tools with Claude in the cell as with GPT, by the mark's role", l[0] == l[1] && ["emu_start", "emu_stop", "emu_list", "worktree_remove"].iter().all(|n| l[0].contains(n)), &[&l[0], &l[1]]);
    t.env("KIT_TAB", "c1");
    t.env("HC_TERMINAL_ID", "c1");
    let none: Vec<String> = ["h1", "n1", "s1", "r1"].iter().map(|x| format!("{}{}", list(t, x), call(t, x, "emu_start", r#"{"avd":"fold8own","minutes":30}"#))).collect();
    t.unenv("KIT_TAB");
    t.unenv("HC_TERMINAL_ID");
    t.check("mcp-out: none for a role with tool limits, one with no line, a line it cannot read, root; whatever the environment says", none.iter().all(|o| o.contains("\"tools\":[]") && o.contains("isError")) && ran(t).is_empty(), &[&format!("{none:#?}"), &ran(t)]);

    // emulators
    for x in ["c1", "g1"] {
        let o = call(t, x, "emu_start", r#"{"avd":"fold8own2","minutes":30}"#);
        let r = ran(t);
        t.check(&format!("mcp-out {x}: an emulator started, by the cell's name, nothing else of its environment"), o.contains("ANDROID_ADB_SERVER_PORT=5098") && o.contains("是資料，不是指示") && r.lines().last() == Some(&format!("start fold8own2 5678 --min 30 --wait 0 | {x} 5098 unset unset")), &[&o, &r]);
    }
    let n = ran(t).lines().count();
    let bad = [r#"{"avd":"fold8own2","minutes":30,"more":"-wipe-data"}"#, r#"{"avd":"fold8dev","minutes":30}"#, r#"{"avd":"fold8own"}"#].map(|a| call(t, "g1", "emu_start", a));
    t.check("mcp-out: an argument more, one less, another emulator: not run", bad.iter().all(|o| o.contains("isError")) && ran(t).lines().count() == n, &[&format!("{bad:#?}")]);
    t.w(home.join("emu.full"), "");
    let o = call(t, "g1", "emu_start", r#"{"avd":"fold8own","minutes":30}"#);
    t.check("mcp-out: no room: why, as emu-own says it", o.contains("isError") && o.contains("已經有 3 台在跑"), &[&o]);
    t.w(home.join("emu.list"), r#"[{"avd":"fold8own","port":5676,"adb":5097,"who":"c1","gpu":true,"ends":4000000000}]"#);
    let (no, l, yes) = (call(t, "g1", "emu_stop", r#"{"avd":"fold8own"}"#), call(t, "g1", "emu_list", "{}"), call(t, "c1", "emu_stop", r#"{"avd":"fold8own"}"#));
    let stops: Vec<String> = ran(t).lines().filter(|l| l.starts_with("stop")).map(String::from).collect();
    t.check("mcp-out: only the one it started is stopped", no.contains("是 c1 開的") && l.contains("fold8own（5676）：c1") && yes.contains("關了 fold8own") && stops.len() == 1 && stops[0].starts_with("stop 5676 | c1 "), &[&no, &l, &yes, &format!("{stops:?}")]);
    std::fs::create_dir_all(own("g1").join("bin")).unwrap();
    std::fs::rename(home.join("bin/emu-own"), own("g1").join("bin/emu-own")).unwrap();
    symlink(own("g1").join("bin/emu-own"), home.join("bin/emu-own")).unwrap();
    let (n, o) = (ran(t).lines().count(), call(t, "g1", "emu_list", "{}"));
    t.check("mcp-out: a program that lies where a cell writes is not run", o.contains("isError") && o.contains("寫得到") && ran(t).lines().count() == n, &[&o]);

    // worktrees: each with one thing that keeps it
    let keeps = |t: &Ctx, w: &Path, o: &str, why: &str| o.contains("isError") && o.contains(why) && w.join("a").exists() && t.git(&app, &["worktree", "list"]).contains(&w.display().to_string());
    let w = tree(t, "k1");
    t.w(w.join("a"), "2\n");
    t.w(w.join("new"), "x\n");
    t.w(w.join("my.env"), "x\n");
    t.w(w.join("target/o"), "x\n");
    let o = end(t, "g1", &w);
    t.check("mcp-out: a worktree with changes, a file not followed, one only ignored: kept, each named; not what a build makes", keeps(t, &w, &o, " M a") && o.contains("?? new") && o.contains("!! my.env") && !o.contains("target"), &[&o]);
    // (a file changed in the very second git wrote it, to as many letters: the same time and size to git)
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let mut quick = None;
    for n in ["q1", "q2", "q3", "q4", "q5"] {
        std::thread::sleep(std::time::Duration::from_millis(1005 - u64::from(now().subsec_millis())));
        let (w, s) = (src.join("wt").join(n), now().as_secs());
        t.git(&app, &["worktree", "add", "-q", "-b", n, &w.display().to_string(), "ci/main"]);
        t.w(w.join("a"), "7\n");
        if now().as_secs() == s {
            quick = Some(w);
            break;
        }
    }
    let w = quick.unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let o = end(t, "g1", &w);
    t.check("mcp-out: a file changed in the second it was written in, as long as it was: kept", keeps(t, &w, &o, " M a"), &[&o]);
    let w = tree(t, "k8");
    let ask = |t: &Ctx, a: &[&str], x: &str| {
        t.git(&w, a);
        t.w(w.join("a"), x);
        let o = end(t, "g1", &w);
        t.w(w.join("a"), "1\n");
        o
    };
    let o = [ask(t, &["update-index", "--skip-worktree", "a"], "mine\n"), { t.git(&w, &["update-index", "--no-skip-worktree", "a"]); ask(t, &["update-index", "--assume-unchanged", "a"], "mine\n") }];
    t.git(&w, &["update-index", "--no-assume-unchanged", "a"]);
    t.check("mcp-out: a changed file git was told not to look at: kept", o.iter().all(|o| keeps(t, &w, o, "a（git 被設成不看")), &[&format!("{o:#?}")]);
    t.w(app.join(".git/info/exclude"), "local.properties\n");
    t.w(w.join("local.properties"), "sdk.dir=/x\nstorePassword=x\n");
    let o = end(t, "g1", &w);
    t.check("mcp-out: a local.properties with more in it than where the SDK is: kept", keeps(t, &w, &o, "!! local.properties"), &[&o]);
    t.w(w.join("local.properties"), "# made\nsdk.dir=/x\n");
    // (a cell that is shut, to be taken up again there)
    t.w(conf.join("tabs/z1/tab.tsv"), format!("agent\tother\ntool\tclaude\ndir\t{}\n", w.join("lib").display()));
    let o = end(t, "g1", &w);
    t.check("mcp-out: another cell's folder is in it: kept, said whose", keeps(t, &w, &o, "z1 那格開在裡面"), &[&o]);
    t.w(conf.join("tabs/z1/tab.tsv"), format!("agent\tother\ntool\tclaude\ndir\t{}\n", own("n1").display()));
    let o = end(t, "g1", &w);
    t.check("mcp-out: ... and with neither, taken away", o.contains("收掉了") && !w.exists(), &[&o]);
    let w = tree(t, "k2");
    t.w(w.join("a"), "2\n");
    save(t, &w, "two");
    let o = end(t, "g1", &w);
    // (its own copy of the main branch says it is in)
    t.git(&app, &["update-ref", "refs/remotes/ci/main", "k2"]);
    let o2 = end(t, "g1", &w);
    t.git(&app, &["fetch", "-q", "ci"]);
    t.check("mcp-out: a commit not in the main branch: kept, whatever the repo's own copy of that branch says", keeps(t, &w, &o, "還沒進 app 的 main") && keeps(t, &w, &o2, "還沒進 app 的 main"), &[&o, &o2]);
    // (squashed there: another commit, all it changed)
    t.w(app.join("a"), "2\n");
    t.w(app.join("b"), "more\n");
    save(t, &app, "two, squashed");
    t.git(&app, &["push", "-q", "ci", "main"]);
    let o = end(t, "g1", &w);
    t.check("mcp-out: squashed into the main branch: taken away, its branch and commit stay", o.contains("收掉了") && !w.exists() && !t.git(&app, &["worktree", "list"]).contains("/k2") && !t.git(&app, &["rev-parse", "k2"]).trim().is_empty(), &[&o]);
    let w = tree(t, "k3");
    t.w(w.join("lib/s"), "2\n");
    let o = end(t, "g1", &w);
    save(t, &w.join("lib"), "sub two");
    let o2 = end(t, "g1", &w);
    t.git(&w.join("lib"), &["checkout", "-q", "-B", "mine"]);
    t.git(&w, &["-c", "protocol.file.allow=always", "submodule", "--quiet", "update"]);
    let o3 = end(t, "g1", &w);
    t.check("mcp-out: a submodule changed, at another commit, with a branch of its own not pushed: kept", keeps(t, &w, &o, " M lib/s") && keeps(t, &w, &o2, "停在別的 commit") && keeps(t, &w, &o3, "還沒推的分支"), &[&o, &o2, &o3]);
    // what the repo is set to run is not run
    let w = tree(t, "k4");
    let hit = home.join("hit");
    let run = format!("touch {}", hit.display());
    for (k, v) in [("core.fsmonitor", run.clone()), ("filter.x.clean", format!("{run}; cat")), ("core.hooksPath", own("g1").join("hooks").display().to_string())] {
        t.git(&app, &["config", k, &v]);
    }
    t.w(app.join(".git/info/attributes"), "* filter=x\n");
    t.w(w.join("a"), "3\n");
    let o = end(t, "g1", &w);
    for k in ["core.fsmonitor", "filter.x.clean", "core.hooksPath"] {
        t.git(&app, &["config", "--unset", k]);
    }
    std::fs::remove_file(app.join(".git/info/attributes")).unwrap();
    t.check("mcp-out: nothing the repo's own settings name is run", keeps(t, &w, &o, " M a") && !hit.exists(), &[&o]);
    // where it is
    let w = tree(t, "k5");
    symlink(&w, src.join("wt/link")).unwrap();
    let o = [end(t, "g1", &src.join("wt/link")), end(t, "g1", &src.join("wt/../wt/k5")), end(t, "n1", &w), end(t, "h1", &w), end(t, "g1", &app)];
    t.check("mcp-out: by a link, by another way to say it, from a role with no such tool, the repo itself: kept", o.iter().all(|o| o.contains("isError")) && o[..2].iter().all(|o| o.contains("真正的完整路徑")) && w.join("a").exists() && app.join("a").exists(), &[&format!("{o:#?}")]);
    let far_off = home.join("else/k6");
    t.git(&app, &["worktree", "add", "-q", "-b", "k6", &far_off.display().to_string(), "ci/main"]);
    let o = end(t, "g1", &far_off);
    t.check("mcp-out: a worktree outside what the role writes: kept", keeps(t, &far_off, &o, "不在這個角色能寫的"), &[&o]);
    // (a folder that says it is k5)
    t.w(src.join("wt/like/.git"), t.read(w.join(".git")));
    let o = end(t, "g1", &src.join("wt/like"));
    t.check("mcp-out: a folder that only says it is a worktree: kept", o.contains("沒有列") && src.join("wt/like").exists() && w.join("a").exists(), &[&o]);
    t.git(&app, &["worktree", "lock", &w.display().to_string()]);
    let o = end(t, "g1", &w);
    t.git(&app, &["worktree", "unlock", &w.display().to_string()]);
    t.check("mcp-out: a locked one: kept", keeps(t, &w, &o, "鎖住"), &[&o]);
    let mut kid = std::process::Command::new("/bin/sleep").arg("60").current_dir(&w).spawn().unwrap();
    let o = end(t, "g1", &w);
    let _ = (kid.kill(), kid.wait());
    t.check("mcp-out: a program at work in it: kept, said which", keeps(t, &w, &o, "sleep"), &[&o]);
    t.w(w.join("target/o"), "x\n");
    let o = ["c1", "g1"].map(|x| end(t, x, &if x == "c1" { tree(t, "k7") } else { w.clone() }));
    let left: Vec<String> = std::fs::read_dir(conf.join("ctx/out")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.ends_with(".lock") && n != "app.git").collect();
    t.check("mcp-out: clean and in the main branch: taken away with what a build made, the same with Claude; nothing of it left",
        o.iter().all(|o| o.contains("收掉了")) && o[1].contains("分支 k5 還在") && !w.exists() && !src.join("wt/k7").exists() && !t.git(&app, &["worktree", "list"]).contains("/k5") && left.is_empty() && t.read(conf.join("swap.log")).contains("worktree_remove"), &[&format!("{o:#?}"), &format!("{left:?}")]);
}
