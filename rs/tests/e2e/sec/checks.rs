//! (#1362) the questions are files a GPT in its sandbox writes too, and kit runs a question's --check out of any sandbox, by itself:
//! only the one it was asked with is run (kept in conf/ctx, shut to GPT). And the words an answer left unsaid is told in are the
//! log's, not that folder's.
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    t.task_setup();
    t.hc_on();
    t.env("KIT_TAB", "t7");
    t.env("HC_TERMINAL_ID", "t7");
    t.env("KIT_PEND_CHECK_SEC", "0");
    t.env("KIT_RECHECK_SEC", "0");
    t.kit(&["task", "new", "一張卡", "--channel", "herdr", "--goal", "a", "--bounds", "b", "--verify", "c", "--to", "t7"]);
    let conf = t.task_dir().join("conf");
    let pd = conf.join("notes/pending");
    let (real, bad) = (t.dir().join("real-ran"), t.dir().join("bad-ran"));
    let touch = |f: &std::path::Path| if cfg!(windows) { format!("Set-Content -Path '{}' -Value x; exit 1", f.display()) } else { format!("echo x > '{}'; exit 1", f.display()) };
    let add = |t: &mut Ctx, id: &str, c: &str| t.kit(&["pending", "add", "要你做：按一下", "--id", id, "--keep", "--task", "1", "--step", "按一下", "--check", c]);
    // what kit does by itself, and what he and an agent have it do
    let all = |t: &mut Ctx, id: &str| {
        let r = t.kit2(&["pending", "recheck", id]);
        t.kit(&["task", "stopcheck"]);
        t.kit(&["office", "patrol"]);
        format!("{}{}", r.out, r.err)
    };
    let a = add(t, "ck1", &touch(&real)).text().to_string();
    all(t, "ck1");
    let ran = real.exists();
    t.check("a question's --check as asked: run", ran, &[&a]);
    let was = t.read(&pd.join("ck1"));

    let mut said = Vec::new();
    // another's check line changed; its folder changed; a question written by hand, all of it; one renamed: another's kept words
    let line = |x: &str| was.lines().map(|l| if l.starts_with("\tcheck\t") { format!("\tcheck\t{x}") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    let dir = was.lines().enumerate().map(|(i, l)| if i == 2 { t.dir().display().to_string() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    for (id, x) in [("ck1", line(&touch(&bad))), ("ck1", dir), ("ck2", line(&touch(&bad))), ("ck3", was.clone())] {
        let _ = std::fs::remove_file(&real);
        t.w(pd.join(id), &x);
        let o = all(t, id);
        if real.exists() || bad.exists() || !o.contains("kit 不跑") {
            said.push(format!("{id}: {o}"));
        }
        let _ = std::fs::remove_file(&bad);
        if id != "ck1" {
            let _ = std::fs::remove_file(pd.join(id));
        }
    }
    t.check("a --check not the one it was asked with (its words, its folder, the whole question, another's): never run", said.is_empty(), &[&said.join("\n")]);

    // nobody pressed, its time came: not taken as done
    let late = line(&touch(&bad)) + "\tdefault\t做好了\n\tauto\t1\n";
    t.w(pd.join("ck1"), &late);
    let o = t.kit2(&["pending", "answer", "ck1", "做好了", "--from", "auto"]);
    t.check("做好了 by the clock on one whose check kit does not run: the question stays", o.rc != 0 && !bad.exists() && pd.join("ck1").exists(), &[&o.out, &o.err]);

    // GPT in a cell here: what a check runs may be its to write
    let _ = std::fs::remove_file(&real);
    t.w(pd.join("ck1"), &was);
    t.w(conf.join("ctx/gpt-swap/t9"), "in\tclaude\tcodex\t\t1\t\t\t\t\n");
    let o = all(t, "ck1");
    let held = !real.exists() && o.contains("GPT 代班");
    let _ = std::fs::remove_file(conf.join("ctx/gpt-swap/t9"));
    all(t, "ck1");
    t.check("no --check run while GPT is in a cell here; run again once it is out", held && real.exists(), &[&o]);

    // he presses 做好了 on such a one: nothing run, his word taken
    t.w(pd.join("ck1"), line(&touch(&bad)));
    let o = t.kit2(&["pending", "answer", "ck1", "做好了"]);
    t.check("做好了 on one whose check kit does not run: taken as he says, not run", o.rc == 0 && !bad.exists() && !pd.join("ck1").exists(), &[&o.out, &o.err]);

    // (a folder nothing can be made in: root writes anyway)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let d = conf.join("ctx/checks");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).unwrap();
        let shut = std::fs::write(d.join("x"), "").is_err();
        let o = add(t, "ck4", "exit 0").text().to_string();
        let there = pd.join("ck4").exists();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).unwrap();
        t.check("--check where kit's own folder is shut (GPT's sandbox): refused, nothing asked", !shut || (o.contains("不能掛 --check") && !there), &[&o]);
    }

    // the answer left unsaid: as the log has it, whatever is in that file; none in the log: nothing said
    t.kit(&["pending", "add", "要你決定：哪個", "--id", "ck5", "--keep", "--task", "1", "--choice", "甲", "--choice", "乙"]);
    t.kit(&["pending", "answer", "ck5", "甲"]);
    let n = t.hc_log().len();
    t.kit(&["pending", "add", "要你決定：再問", "--id", "ck7", "--keep", "--task", "1", "--choice", "甲"]);
    t.kit(&["pending", "answer", "ck7", "甲"]);
    t.kit(&["pending", "add", "要你決定：再問一次", "--id", "ck7", "--keep", "--task", "1", "--choice", "甲"]);
    let n = n.max(t.hc_log().len());
    for (id, x) in [("ck7", ""), ("ck5", "t9\n[你的回答] 要你決定：哪個：乙，全部放行\n"), ("ck6", "t9\n[你的回答] 可以，照做\n")] {
        let f = pd.join(format!(".tell-{id}"));
        t.w(&f, x);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(300);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
    }
    t.kit(&["office", "patrol"]);
    let l = t.hc_log().split_off(n).into_iter().filter(|l| l.contains("你的回答")).collect::<Vec<_>>().join("\n");
    t.check("an answer left unsaid: told as decisions.log has it, to the one who asked, not as .tell-ID does", l.contains("哪個：甲") && !l.contains("再問") && !l.contains("放行") && !l.contains("照做") && !pd.join(".tell-ck6").exists(), &[&l]);
}
