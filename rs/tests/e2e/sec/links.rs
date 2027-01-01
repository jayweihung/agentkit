//! (#1362) kit outside a sandbox writes and reads in folders a GPT in its sandbox writes too (conf/notes, the pages cells show): a
//! link GPT leaves there under any name kit uses, for a file or a folder, is not followed (rs/src/nf.rs). Every file and folder an
//! ordinary day of kit leaves is made a link in turn, and the same day gone through again. Unix only (Windows has no such sandbox).
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};

fn all(d: &Path, v: &mut Vec<PathBuf>) {
    let mut l: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect();
    l.sort();
    for x in l {
        v.push(x.clone());
        if x.is_dir() && !x.is_symlink() {
            all(&x, v);
        }
    }
}
fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() {
        let to = b.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("unix only (a link another program leaves)");
    }
    #[cfg(unix)]
    links(t);
}

/// a day of kit in tab t7: what it said, all of it
#[cfg(unix)]
fn day(t: &Ctx) -> String {
    let mut o = String::new();
    let sha = "a".repeat(40);
    for a in [
        &["note", "甲\n乙"][..],
        &["note", "丙"],
        &["note", "--page", "丁"],
        &["note"],
        &["note", "--history"],
        &["task", "new", "一張卡", "--channel", "herdr", "--goal", "a", "--bounds", "b", "--verify", "c", "--to", "t7"],
        &["task", "act", "1", "做一件", "--agent", "t7"],
        &["task", "act", "1", "等一件", "--agent", "t8", "--wait", "on:x"],
        &["task", "say", "1", "說一句", "--page", "p.md"],
        &["task", "say", "1", "一張圖", "--shot", "p.png"],
        &["task", "design", "1", "--cat", "--page", "p.md"],
        &["task", "take", "1"],
        &["task", "show", "1"],
        &["task", "list", "--json"],
        &["task", "stopcheck"],
        &["task", "meet", "1", "--with", "qa"],
        &["channel", "say", "herdr", "大家好"],
        &["office", "say", "一句"],
        &["pending", "add", "一題", "--id", "q1", "--choice", "好", "--choice", "不好", "--task", "1"],
        &["pending", "answer", "q1", "好"],
        &["pending"],
        &["pending", "done", "q1"],
        &["event", "on", "x", "done"],
        &["event", "review", &sha, "pass", "--task", "1"],
        &["office", "patrol", "--here"],
        &["office", "report", "一句早報"],
        &["office", "metrics"],
        &["task", "done", "1", "下次先看這裡", "--proof", "p.md"],
        &["list"],
    ] {
        o.push_str(&format!("$ {}\n{}\n", a.join(" "), t.kit(a).text()));
    }
    o
}

#[cfg(unix)]
fn links(t: &mut Ctx) {
    t.task_setup();
    t.hc_on();
    t.env("KIT_TAB", "t7");
    t.env("HC_TERMINAL_ID", "t7");
    t.env("CODEX_THREAD_ID", "01a00000-0000-7000-8000-000000000001");
    let w = t.task_dir().join("My.Repo");
    let conf = t.task_dir().join("conf");
    t.w(w.join("p.md"), "# 稿\n");
    t.w(w.join("p.png"), "\u{89}PNG\r\n");
    t.w(conf.join("office.conf"), "machine=hm\n");
    let page = t.home().join(".config/herdr-app/mods/agent-page");
    t.w(page.join("main.js"), "");
    let first = day(t);
    // (long enough that kit note writes it anew, history.tmp)
    let old: String = (0..700).map(|i| format!("{i}\tclaude\t1\tt7\tdev\t/x\tGPT\n")).collect();
    t.w(conf.join("notes/history.tsv"), &old);
    let keep = t.dir().join("keep");
    let (open, to) = ([conf.join("notes"), page.join(".pages")], [keep.join("notes"), keep.join("pages")]);
    open.iter().zip(&to).for_each(|(a, b)| copy(a, b));
    let mut names = vec![];
    for (a, b) in open.iter().zip(&to) {
        let mut v = vec![];
        all(b, &mut v);
        let v: Vec<PathBuf> = v.iter().map(|x| a.join(x.strip_prefix(b).unwrap())).collect();
        for x in &v {
            names.push((x.clone(), keep.join(if a.ends_with("notes") { "notes" } else { "pages" }).join(x.strip_prefix(a).unwrap()).is_dir()));
            // (the name kit writes one by before it takes its place)
            names.push((PathBuf::from(format!("{}.tmp", x.display())), false));
            names.push((x.with_extension("tmp"), false));
        }
    }
    names.sort();
    names.dedup();
    let out = t.dir().join("out");
    let (mut bad, mut read, mut n) = (vec![], vec![], 0);
    for (x, dir) in &names {
        for (a, b) in open.iter().zip(&to) {
            let _ = std::fs::remove_dir_all(a);
            copy(b, a);
        }
        let _ = std::fs::remove_dir_all(&out);
        // (what it goes to has what kit looks for there, so that kit goes on with it)
        if *dir {
            let _ = std::fs::rename(x, &out);
            let mut v = vec![];
            all(&out, &mut v);
            v.iter().filter(|f| f.is_file()).for_each(|f| std::fs::write(f, format!("{}ZSECRET\n", std::fs::read_to_string(f).unwrap_or_default())).unwrap());
        } else {
            t.w(out.join("rc"), format!("{}ZSECRET\n", std::fs::read_to_string(x).unwrap_or_default()));
            let _ = std::fs::remove_file(x);
        }
        let dest = if *dir { out.clone() } else { out.join("rc") };
        let Ok(()) = std::os::unix::fs::symlink(&dest, x) else { continue };
        n += 1;
        let was = tree(&out);
        // (read first, as they are; then the day, which writes some anew)
        let mut said: String = [&["task", "design", "1", "--cat", "--page", "p.md"][..], &["note", "--history"], &["task", "show", "1"], &["task", "list"], &["pending"]].iter().map(|a| t.kit(a).text().to_string()).collect();
        said.push_str(&day(t));
        if tree(&out) != was {
            bad.push(x.strip_prefix(t.dir()).unwrap().display().to_string());
        }
        if said.contains("ZSECRET") {
            read.push(x.strip_prefix(t.dir()).unwrap().display().to_string());
        }
    }
    let cards = first.contains("開了任務 #1") && first.contains("進度記下了") && first.contains("記在任務 #1 了") && first.contains("# 稿");
    t.check("links: a day of kit leaves its files (what is made a link in turn)", cards && n > 30 && names.iter().any(|x| x.0.ends_with("history.tmp")) && names.iter().any(|x| x.0.ends_with("t7/status.json.tmp")), &[&n.to_string(), &first]);
    t.check("links: none written through", bad.is_empty(), &[&bad.join("\n")]);
    t.check("links: none read through", read.is_empty(), &[&read.join("\n")]);
    // (a machine with no App: the pages in agent-page's folder itself)
    let _ = std::fs::remove_file(page.join("main.js"));
    for (f, is_dir) in [("t7/status.json", false), ("t7/status.json.tmp", false), ("t7", true)] {
        let _ = std::fs::remove_dir_all(page.join("pages"));
        let _ = std::fs::remove_dir_all(&out);
        t.w(out.join("rc"), "his\n");
        let x = page.join("pages").join(f);
        std::fs::create_dir_all(x.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(if is_dir { out.clone() } else { out.join("rc") }, &x).unwrap();
        let was = tree(&out);
        let c = t.kit(&["note", "--page", "查到第三頁；下一步寫完"]);
        t.check(&format!("links: a machine with no App: pages/{f} not written through (#1362)"), tree(&out) == was, &[&c]);
    }
    let _ = std::fs::remove_dir_all(page.join("pages"));
    t.w(page.join("main.js"), "");

    // a file there given to a cell of another machine: hc follows a link, kit gives it a copy it read itself
    for (a, b) in open.iter().zip(&to) {
        let _ = std::fs::remove_dir_all(a);
        copy(b, a);
    }
    let (log, notes) = (t.dir().join("put.log"), t.task_dir().join("conf/notes"));
    let hc = t.task_dir().join("fakehc/bin/hc");
    let _ = std::fs::remove_file(&hc);
    t.w(&hc, format!("#!/bin/sh\nif [ \"$1\" = put ]; then shift; [ \"$1\" = --json ] && shift; cat \"$2\" >> '{}'; echo '{{\"path\": \"/there/x\"}}'; exit 0; fi\necho '{{\"address\": \"far/t5\", \"state\": \"live\"}}'\n", log.display()));
    std::fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let secret = t.dir().join("secret");
    t.w(&secret, "ZSECRET\n");
    t.w(notes.join("plain.md"), "平常的檔\n");
    std::os::unix::fs::symlink(&secret, notes.join("link.md")).unwrap();
    std::fs::create_dir_all(t.dir().join("sd")).unwrap();
    t.w(t.dir().join("sd/in.md"), "ZSECRET\n");
    std::os::unix::fs::symlink(t.dir().join("sd"), notes.join("ld")).unwrap();
    let mut said = String::new();
    for f in ["plain.md", "link.md", "ld/in.md"] {
        said += t.kit(&["channel", "say", "herdr", "看這個檔", "--for", "far/t5", "--file", &notes.join(f).display().to_string()]).text();
        said += t.kit(&["task", "say", "1", "看這個檔", "--to", "far/t5", "--page", &notes.join(f).display().to_string()]).text();
    }
    // the same out of kit's folders: a cell's own, where GPT left one to what it may not read, and hard links; a page only named
    let (conf, work) = (t.task_dir().join("conf"), t.dir().join("work"));
    t.w(conf.join("secret/key-1"), "ZSECRET\n");
    // (a folder, all of one in two ways, and one with a * on the way twice: what the sandbox takes, this takes)
    std::fs::create_dir_all(&work).unwrap();
    let m = t.dir().join("mine").display().to_string();
    let deny = format!("fence.deny={m}, {m}2/**, {m}3/*, {m}4/*/in/*/k.md");
    t.w(conf.join("office.conf"), format!("{}{deny}\n", std::fs::read_to_string(conf.join("office.conf")).unwrap_or_default()));
    for (i, f) in ["mine/k.md", "mine2/k.md", "mine3/k.md", "mine4/x/in/y/k.md"].iter().enumerate() {
        t.w(t.dir().join(f), "ZSECRET\n");
        std::os::unix::fs::symlink(t.dir().join(f), work.join(format!("m{i}.md"))).unwrap();
    }
    // (a pipe left there: kit does not wait on it)
    let pipe = std::process::Command::new("mkfifo").arg(work.join("pipe.md")).status().is_ok_and(|s| s.success());
    t.w(work.join("ok.md"), "自己寫的\n");
    std::os::unix::fs::symlink(conf.join("secret/key-1"), work.join("a.md")).unwrap();
    std::os::unix::fs::symlink(t.dir().join("mine"), work.join("d")).unwrap();
    std::fs::hard_link(conf.join("secret/key-1"), work.join("h.md")).unwrap();
    // (a folder of kit's reached by another link)
    std::os::unix::fs::symlink(conf.join("secret/key-1"), notes.join("sl.md")).unwrap();
    std::os::unix::fs::symlink(&notes, work.join("via")).unwrap();
    for f in ["ok.md", "a.md", "d/k.md", "h.md", "via/sl.md", "m0.md", "m1.md", "m2.md", "m3.md", "pipe.md"] {
        said += t.kit(&["task", "say", "1", "看這個檔", "--to", "far/t5", "--page", &work.join(f).display().to_string()]).text();
        said += t.kit(&["channel", "say", "herdr", "看這個檔", "--for", "far/t5", "--file", &work.join(f).display().to_string()]).text();
    }
    let pages = t.home().join(".config/herdr-app/mods/agent-page/.pages/t7");
    t.w(pages.join("1231-demo-real.html"), "真的那頁\n");
    std::os::unix::fs::symlink(conf.join("secret/key-1"), pages.join("1231-demo-foo.html")).unwrap();
    for w in ["demo-real", "demo-foo"] {
        said += t.kit(&["task", "say", "1", &format!("請看說明頁 {w}，謝謝"), "--to", "far/t5"]).text();
    }
    let mut kept = Vec::new();
    all(&conf.join("notes"), &mut kept);
    let kept: Vec<String> = kept.iter().filter(|f| f.is_file() && !f.is_symlink() && !f.starts_with(notes.join("ld")) && std::fs::read_to_string(f).is_ok_and(|x| x.contains("ZSECRET"))).map(|f| f.display().to_string()).collect();
    t.check("links: none of it kept on the card", kept.is_empty(), &[&kept.join("\n"), &said]);
    let got = t.read(&log);
    let left = std::fs::read_dir(t.task_dir().join("conf/ctx")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("put."));
    t.check("links: a file there put on another machine: its own words, never what a link leads to; no copy left", ["平常的檔", "自己寫的", "真的那頁"].iter().all(|x| got.contains(x)) && !got.contains("ZSECRET") && !left && pipe, &[&got, &said, &hc.display().to_string()]);
    // a picture on a card: the same (its first bytes are looked at before, by its name)
    let png = b"\x89PNG\r\n\x1a\n-ZPICTURE-";
    std::fs::write(t.dir().join("mine/p.png"), png).unwrap();
    std::fs::write(work.join("ok.png"), png).unwrap();
    std::os::unix::fs::symlink(t.dir().join("mine/p.png"), work.join("no.png")).unwrap();
    let shot = |t: &mut Ctx, f: &str| t.kit(&["task", "say", "1", "一張圖", "--shot", &work.join(f).display().to_string()]).text().to_string();
    let (y, n) = (shot(t, "ok.png"), shot(t, "no.png"));
    // the cards on another machine: a page's and a picture's bytes go there on hc exec's stdin (base64)
    let (far, sent) = (t.dir().join("far"), t.dir().join("exec.log"));
    t.w(far.join("office.conf"), format!("tasks=store\nmachine=far1\n{deny}\n"));
    t.w(&hc, format!("#!/bin/sh\ncase \"$*\" in *--help) echo --ttl; exit 0;; esac\n[ \"$1\" = exec ] && cat >> '{}'\necho '{{}}'\n", sent.display()));
    std::fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    t.env("AGENTKIT_CONFIG", &far);
    let mut o = String::new();
    for f in ["ok.md", "m0.md", "m1.md", "m2.md", "m3.md", "h.md", "pipe.md"] {
        o += t.kit(&["task", "say", "1", "看這個檔", "--page", &work.join(f).display().to_string()]).text();
    }
    o += &shot(t, "ok.png");
    o += &shot(t, "no.png");
    t.env("AGENTKIT_CONFIG", &conf);
    let sent = t.read(&sent); // (base64: 自己寫的, the picture, ZSECRET)
    t.check(
        "links: a picture, and what goes to the cards on another machine: the same, never what may not be read",
        !y.contains("沒送") && n.contains("沒送") && sent.contains("6Ieq5bex5a+r55qECg==") && sent.matches("iVBORw0KGgotWlBJQ1RVUkUt").count() == 1 && !sent.contains("WlNFQ1JFVAo="),
        &[&y, &n, &o, &sent],
    );
}

/// every file below D, its words and when it was written
#[cfg(unix)]
fn tree(d: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut v = vec![];
    all(d, &mut v);
    v.into_iter().map(|x| (x.clone(), std::fs::read(&x).unwrap_or_default())).collect()
}
