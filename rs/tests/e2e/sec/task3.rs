//! kit task, continued (tests/sh/task3.sh and tests/ps/task3.ps1): what you say on a card goes to the one who took it, --on M,
//! the 3 shas on a card, a meeting's step and options, task page, queued messages (one key a thing), act N K alone,
//! check-commit, mine, the Stop hook's commits, sendcheck and codex-guard (Linux, Mac); pending --fyi and undo, shots,
//! --wait ci:<sha>@next, 驗收 通過, task_title (Windows). The two old scripts did their steps on their own cards, so each OS
//! keeps its own flow. What compared kit.ps1 with kit (sh's if [ -n "$PWSH" ] blocks) is not here: kit.ps1 is gone.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::{Ctx, Out};
use std::path::Path;
use task_env::*;

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    if t.win() {
        ps(t, &x)
    } else {
        sh(t, &x)
    }
    ask_shots(t, &x);
}

/// (#1097) a 驗收／看一下 question has its pictures (kit pending --json's shots)
fn ask_shots(t: &mut Ctx, x: &Tk) {
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    let img = x.tk.join("shot a.png");
    t.w(&img, [0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x41, 0x42]);
    let imgs = img.to_string_lossy().into_owned();
    let acc = |t: &mut Ctx, id: &str, card: &str, what: &str, more: &[&str]| {
        let mut a = vec!["pending", "add", "--how", "身分：t7；在哪：這台；跑了：全部", "--keep", "--id", id, "--task", card, what, "--choice", "通過", "--choice", "要改"];
        a.extend(more);
        t.kit(&a)
    };
    let shots = |t: &mut Ctx, id: &str| jp(&t.kit_out(&["pending", "list", "--json"])).at("pending").find_s("id", id).at("shots").clone();
    let v = new_id(t, &["驗收要有圖"]);
    let (n0, n1) = (acc(t, "p0", &v, "驗收：沒圖", &[]), acc(t, "p0", &v, "看一下：沒圖", &[]));
    let n2 = acc(t, "p0", &v, "驗收：兩個都寫", &["--shot", &imgs, "--no-shot", "後端"]);
    let none = !x.conf.join("notes/pending/p0").exists();
    let n3 = acc(t, "p1", &v, "驗收：只改後端", &["--no-shot", "只改背景程式"]);
    let s1 = shots(t, "p1");
    let l1 = t.kit(&["pending"]);
    t.kit(&["pending", "done", "p1"]);
    t.env("KIT_TAB", "t7");
    let n4 = acc(t, "p2", &v, "驗收：帶圖", &["--shot", &imgs]);
    t.unenv("KIT_TAB");
    tk(t, &["say", &v, "後來的別張", "--shot", &imgs]);
    let s2 = shots(t, "p2");
    let nm2 = s2.at("0.name").s().to_string();
    let b2 = t.kit_out(&["task", "shot", &v, &nm2]);
    t.check(
        "#1097 pending add: a 驗收 or 看一下： on a card with no picture refused (says --shot, --no-shot); --no-shot why: hung, said in the list; --shot: kept on the card, that question's shots (not one attached later); pending list --json",
        n0.rc != 0 && n0.has("--shot <截圖檔>") && n0.has("--no-shot") && n1.rc != 0 && n1.has("--shot <截圖檔>") && n2.rc != 0 && none && n3.rc == 0 && s1.arr().is_empty() && l1.has("沒附圖：只改背景程式")
            && n4.rc == 0 && s2.arr().len() == 1 && nm2.ends_with("-ask-shot_a.png") && s2.at("0.at").n() > 1e12 && s2.at("0.by").is_s("dev") && b64_len(b2.text().trim()) == Some(10),
        &[&n0, &n1, &n2, &n3, &l1, &n4, &format!("{s2:?}")],
    );
    // (none given: the last lot the tab that asked attached; the lot: within 15 minutes of its newest)
    let w = new_id(t, &["之前附過圖"]);
    let mut c = t.read(&x.card(&w));
    let t0: i64 = c.split('\t').next().unwrap().parse().unwrap();
    for (dt, tab, name) in [(-5000, "t7", "1-say-old.png"), (-800, "t7", "2-say-a.png"), (-10, "t7", "3-say-b.png"), (-5, "t8", "4-say-other.png")] {
        c += &format!("{}\tshot\tdev\t{tab}\t{name}\t|10\n", t0 + dt);
    }
    t.w(&x.card(&w), &c);
    let names = |j: &J| j.arr().iter().map(|s| s.at("name").s().to_string()).collect::<Vec<_>>().join(",");
    t.env("KIT_TAB", "t7");
    let n5 = acc(t, "p3", &w, "驗收：之前附的", &[]);
    let s3 = names(&shots(t, "p3"));
    t.kit(&["pending", "done", "p3"]);
    t.env("KIT_TAB", "t9");
    acc(t, "p4", &w, "驗收：圖是別格附的", &[]);
    acc(t, "p5", &w, "選哪個", &[]);
    let (s4, s5) = (names(&shots(t, "p4")), names(&shots(t, "p5")));
    t.unenv("KIT_TAB");
    t.check(
        "#1097 no --shot: the asking tab's last lot (15 minutes); it has none: anyone's on a 驗收, nothing on another question",
        n5.rc == 0 && s3 == "2-say-a.png,3-say-b.png" && s4 == "2-say-a.png,3-say-b.png,4-say-other.png" && s5.is_empty(),
        &[&n5, &s3, &s4, &s5],
    );
    for id in ["p2", "p4", "p5"] {
        t.kit(&["pending", "done", id]);
    }
}

/// tk ARGS with HC_TERMINAL_ID=TAB (2>&1)
fn tt(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at(t, tab, &v)
}
/// tk ARGS with HC_TERMINAL_ID=TAB (2>/dev/null)
fn tto(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at_out(t, tab, &v)
}
fn has(p: &Path, s: &str) -> bool {
    std::fs::read_to_string(p).unwrap_or_default().contains(s)
}
fn code(o: &Out) -> String {
    jp(o).at("error.code").s().to_string()
}
fn lines_of(p: &Path) -> Vec<String> {
    file_lines(p)
}
fn line(o: &str, l: &str) -> bool {
    o.lines().any(|x| x == l)
}
/// PATH="DIR:$PATH" kit ARGS (ERR: 2>&1, else 2>/dev/null); PATH back to ctx's after
fn pk(t: &mut Ctx, dir: &Path, err: bool, a: &[&str]) -> Out {
    t.path_first(&[dir]);
    let o = if err { t.kit(a) } else { t.kit_out(a) };
    t.path_reset();
    o
}
/// a script, made runnable
fn script(t: &Ctx, p: &Path, s: &str) {
    t.w(p, s);
    t.run("chmod", &["+x", &p.to_string_lossy()]);
}
/// git commit --allow-empty in W (-m each of MSGS)
fn commit(t: &Ctx, w: &Path, msgs: &[&str]) {
    let mut a = vec!["-c", "user.name=t", "-c", "user.email=t@e", "commit", "-q", "--allow-empty"];
    for m in msgs {
        a.push("-m");
        a.push(m);
    }
    t.git(w, &a);
}
/// "HH:MM" ([0-2][0-9]:[0-5][0-9])
fn hhmm(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5 && (b'0'..=b'2').contains(&b[0]) && b[1].is_ascii_digit() && b[2] == b':' && (b'0'..=b'5').contains(&b[3]) && b[4].is_ascii_digit()
}
/// a JSON string of S (python's json.dumps, ensure_ascii=False)
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------- Linux, Mac: tests/sh/task3.sh ----------
fn sh(t: &mut Ctx, x: &Tk) {
    let td = x.td.clone();
    let w = x.w.clone();
    let fhc = x.fhc.join("bin");
    let far = x.tk.join("far");
    let f2 = x.tk.join("fhc2");
    t.w(&far.join("tabs/t5/tab.tsv"), "agent\tdev5\n");
    t.w(&far.join("office.conf"), "tasks=store\nmachine=far1\n");
    // a fake hc: exec --on store runs kit with the card machine's config, its --env only (as a real one there would)
    script(
        t,
        &f2.join("hc"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{f2}/log\"\n[ \"$1\" = exec ] || {{ echo \"{{\\\"queued\\\":true}}\"; exit 0; }}\n[ \"$3\" = store ] || {{ echo \"{{\\\"error\\\":{{\\\"kind\\\":\\\"machine_unknown\\\"}}}}\" >&2; exit 4; }}\nshift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK\nwhile [ \"$1\" != -- ]; do [ \"$1\" = --env ] && export \"$2\"; shift 2; done\nshift 2; cd / && PATH=\"{fhc}:$PATH\" AGENTKIT_CONFIG=\"{conf}\" exec \"{kit}\" \"$@\"\n",
            f2 = f2.display(),
            fhc = fhc.display(),
            conf = x.conf.display(),
            kit = t.kit_rs().display()
        ),
    );
    t.w(&f2.join("log"), "");
    // fk: in W with PATH="$F2:$PATH" HC_TERMINAL_ID=t5 AGENTKIT_CONFIG="$FAR"
    let fk = |t: &mut Ctx, err: bool, a: &[&str]| -> Out {
        t.env("HC_TERMINAL_ID", "t5");
        t.env("AGENTKIT_CONFIG", &far);
        let o = pk(t, &f2, err, a);
        t.unenv("HC_TERMINAL_ID");
        t.env("AGENTKIT_CONFIG", &x.conf);
        o
    };
    fk(t, true, &["channel", "set", "mine", "--repo", "my-repo", "--agent", "far1/t5"]); // (this repo's channel, as tests/sh/task2.sh left it)
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)
    // ---------- what you say on a card goes to the one who took it (else the supervisor), the card waits for its answer; a tab on another machine answers with --on (kit 0.31.9, kit api 1.45) ----------
    let u = new_id(t, &["問問看"]);
    x.log_clear();
    t.hc_on();
    let o1 = tk(t, &["say", &u, "誰在看？"]);
    t.hc_off();
    tt(t, "t7", &["take", &u]);
    t.hc_on();
    let out = tko(t, &["say", &u, "這個?", "--json"]);
    t.hc_off();
    let o2 = show(t, &u);
    let l = t.hc_log();
    let reps: Vec<(String, Option<bool>)> = o2.at("thread").arr().iter().filter(|e| e.at("kind").is_s("reply")).map(|e| (e.at("text").s().to_string(), if e.at("answered").there() { Some(e.at("answered").t()) } else { None })).collect();
    let pre = format!("send --json --queue --key task:{u}:");
    let post = format!(":2 t3 [#mine #{u}] 站長問：誰在看？（回：kit task say {u} --kind reply '…'）");
    let ll = cut(&last_line(&x.card(&u)), &[2, 3, 4, 5, 6]);
    t.check(
        "task say from you: to the one who took it (none: the supervisor), 站長問 and how to answer, asked; the card: asking (the oldest not answered), your lines answered false",
        o1.text() == format!("記在任務 #{u} 了，送給 boss 了，等 boss 回")
            && jp(&out).is(&format!(r#"{{"id":{u},"kind":"reply","sent":true,"to":["t7"],"asked":"dev","auto_act":null}}"#))
            && l.iter().any(|x| x.strip_prefix(&pre).and_then(|r| r.strip_suffix(&post)).is_some_and(|m| !m.is_empty() && m.bytes().all(|c| c.is_ascii_digit())))
            && l.iter().any(|x| x.contains(&format!(" t7 [#mine #{u}] 站長問：這個?（回：kit task say {u} --kind reply")))
            && o2.at("asking.to").is_s("boss")
            && o2.at("asking.at").n() > 1e12
            && reps == [("誰在看？".to_string(), Some(false)), ("這個?".to_string(), Some(false))]
            && ll == "reply\t\t\t這個?\tdev",
        &[&o1, &out, &l.join("\n"), &ll],
    );
    tt(t, "t7", &["say", &u, "巡邏：不算"]);
    let o1 = show(t, &u);
    tt(t, "t7", &["say", &u, "--kind", "reply", "在看了"]);
    let o2 = show(t, &u);
    let o3 = jp(&tko(t, &["list", "--json"]));
    let ans: Vec<Option<bool>> = o2.at("thread").arr().iter().filter(|e| e.at("text").is_s("誰在看？") || e.at("text").is_s("這個?")).map(|e| if e.at("answered").there() { Some(e.at("answered").t()) } else { None }).collect();
    let asking: Vec<bool> = o3.at("tasks").arr().iter().filter(|c| c.at("id").is_n(u.parse().unwrap())).map(|c| c.at("asking").null()).collect();
    t.check(
        "task: a word from an agent answers your lines before it (a patrol line not): asking null, answered true",
        o1.at("asking").there()
            && !o1.at("asking").null()
            && o2.at("asking").null()
            && ans == [Some(true), Some(true)]
            && o2.at("thread").arr().iter().filter(|e| !e.at("agent").s().is_empty()).all(|e| !e.keys().iter().any(|k| k == "answered"))
            && asking == [true],
        &[&format!("{o2:?}")],
    );
    t.w(&far.join("office.conf"), "machine=far1\n");
    t.w(&far.join("tabs/t5/tab.tsv"), "agent\tdev5\n");
    t.w(&f2.join("log"), "");
    x.log_clear();
    let out = fk(t, false, &["task", "say", &u, "--on", "store", "--kind", "reply", "遠端回的", "--json"]);
    let e1 = fk(t, true, &["task", "say", &u, "--on", "bad/x", "y"]);
    let oc = x.conf.join("office.conf");
    t.w(&oc, format!("{}machine=store\n", t.read(&oc)));
    t.hc_on();
    let o2 = tt(t, "t7", &["meet", &u, "--with", "far1/t5", "遠端看一下"]);
    tk(t, &["say", &u, "--to", "far1/t5", "你那邊呢"]);
    let o4 = tk(t, &["say", &u, "--on", "store", "這台就是"]);
    t.hc_off();
    let rest: String = t.read(&oc).lines().filter(|l| *l != "machine=store").map(|l| format!("{l}\n")).collect();
    t.w(&oc, rest);
    let f2l = lines_of(&f2.join("log"));
    let l = t.hc_log();
    t.check(
        "task --on M: no tasks= here: run on M (hc exec) as <machine>/<tab>; a bad name: usage; to a tab on another machine, a meeting and your question say --on <this machine> in how to answer; --on this machine itself: here",
        out.rc == 0
            && jp(&out).at("id").is_n(u.parse().unwrap())
            && f2l.iter().any(|l| l.starts_with("exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 ") && l.ends_with(&format!("-- kit task say {u} --kind reply 遠端回的 --json")))
            && f2l.iter().filter(|l| l.starts_with("exec")).count() == 1
            && lines_of(&x.card(&u)).iter().any(|l| l.ends_with("\treply\tdev5\tfar1/t5\t遠端回的\t"))
            && e1.rc != 0
            && e1.has("--on 只能是")
            && l.iter().any(|x| x.contains(&format!(" far1/t5 [#mine #{u}] 開會：遠端看一下。請用 kit task say {u} --on store --kind reply 回你的看法")))
            && l.iter().any(|x| x.contains(&format!(" far1/t5 [#mine #{u}] 站長問：你那邊呢（回：kit task say {u} --on store --kind reply '…'）")))
            && o4.text() == format!("記在任務 #{u} 了，送給 dev 了，等 dev 回"),
        &[&out, &e1, &o2, &o4, &f2l.join("\n"), &l.join("\n")],
    );
    // (#961) the owner's window there (no tab): KIT_DESK=1 goes along only when desk= there lists that machine
    t.w(&f2.join("log"), "");
    let own = |t: &mut Ctx, conf: &str| {
        t.w(&far.join("office.conf"), conf);
        t.env("AGENTKIT_CONFIG", &far);
        t.env("KIT_TAB_PARENTS", "0");
        let o = pk(t, &f2, true, &["task", "show", &u]);
        t.unenv("KIT_TAB_PARENTS");
        t.env("AGENTKIT_CONFIG", &x.conf);
        o
    };
    let k1 = own(t, "tasks=store\nmachine=far1\n");
    let k2 = own(t, "tasks=store\nmachine=far1\ndesk=pc, far1\n");
    t.w(&far.join("office.conf"), "tasks=store\nmachine=far1\n");
    let kl: Vec<String> = lines_of(&f2.join("log")).into_iter().filter(|l| l.starts_with("exec")).collect();
    t.check("a call with no tab there: KIT_DESK=1 sent only with this machine in its own desk=", kl.len() == 2 && !kl[0].contains("KIT_DESK") && kl[1].contains(" --env KIT_DESK=1 "), &[&k1, &k2, &kl.join("\n")]);
    t.env("AGENTKIT_CONFIG", &far);
    let st = t.kit(&["status", "--json"]);
    t.env("AGENTKIT_CONFIG", &x.conf);
    let sh = t.kit(&["status", "--json"]);
    t.check("status --json: the cards on another machine: which one, and what they call this one; the cards here: neither", st.has("\"tasks_on\": \"store\",\n  \"tasks_as\": \"far1\"") && sh.has("\"tasks\"") && !sh.has("tasks_on") && !sh.has("tasks_as"), &[&st, &sh]);
    // ---------- the 3 shas on a card (sent for review, reviewed OK, installed); a meeting's step, options, the one recommended, each member's reply (kit 0.32.0, kit api 1.46) ----------
    let v = new_id(t, &["送審看看"]);
    commit(t, &w, &["x"]);
    let h = t.git(&w, &["rev-parse", "HEAD"]);
    let ht = t.git(&w, &["rev-parse", "HEAD^{tree}"]);
    let hn = {
        let o = t.run("hostname", &["-s"]);
        if o.rc == 0 && !o.text().is_empty() { o.text().to_string() } else { t.run("uname", &["-n"]).text().to_string() }
    };
    let h7 = &h[..7];
    let o1 = tk(t, &["set", &v, "sent"]);
    let o2 = show(t, &v);
    tk(t, &["set", &v, "reviewed", h7]);
    let o3 = show(t, &v);
    tk(t, &["set", &v, "live", "0123abc"]);
    let o4 = tko(t, &["show", &v]);
    let o5 = tk(t, &["set", &v, "live", "xyz"]);
    let o6 = jp(&tko(t, &["list", "--json"]));
    let o7 = tk(t, &["set", &v, "sent", "--machine", "m1"]);
    let vn: f64 = v.parse().unwrap();
    t.check(
        "task set sent|reviewed|live: none given: git HEAD here, a short one made whole, each with its tree; live: this machine's; ok when sent and reviewed agree; a bad sha, --machine not on live: usage",
        o1.rc == 0
            && o1.text() == format!("任務 #{v} 的 sent 改成：{h}")
            && o2.at("shas").is(&format!(r#"{{"sent":"{h}","sent_tree":"{ht}","sent_kind":"git","sent_how":"reported","reviewed":null,"reviewed_tree":null,"reviewed_kind":null,"reviewed_how":null,"live":[],"ok":false,"same":false}}"#))
            && o3.at("shas.reviewed").is_s(&h)
            && o3.at("shas.reviewed_tree").is_s(&ht)
            && o3.at("shas.ok").t()
            && o3.at("shas.same").f()
            && line(o4.text(), &format!("送審：{h7}　審查 OK：{h7}　實際裝的：{hn} 0123abc（回報）（送審和審查一樣；{hn} 裝的不一樣）"))
            && o5.rc != 0
            && o5.has("sha 只能是")
            && o6.at("tasks").find("id", vn).at("shas.live").is(&format!(r#"[{{"machine":"{hn}","kind":"git","sha":"0123abc","tree":null,"from":null,"how":"reported","same":false}}]"#))
            && o7.rc != 0
            && o7.has("只給 live"),
        &[&o1, &format!("{o2:?}"), &o4, &o5, &o7],
    );
    commit(t, &w, &["patched"]);
    let p = t.git(&w, &["rev-parse", "HEAD"]);
    let p7 = &p[..7];
    let o1 = tk(t, &["set", &v, "live", &p, "--machine", "win"]);
    tk(t, &["set", &v, "live", "--read", &w.to_string_lossy()]);
    let o2 = show(t, &v);
    let o3 = tko(t, &["show", &v]);
    tk(t, &["set", &v, "live", "0123abc", "--machine", "mac"]);
    let o4 = show(t, &v);
    let o5 = tko(t, &["show", &v]);
    let u2 = new_id(t, &["舊的"]);
    let cu = x.card(&u2);
    t.w(&cu, format!("{}{}\tset\t\t\t{h}\tlive\n", t.read(&cu), now()));
    let o6 = show(t, &u2);
    let ms: Vec<(String, bool)> = o4.at("shas.live").arr().iter().map(|l| (l.at("machine").s().to_string(), l.at("same").t())).collect();
    t.check(
        "live each machine its own; --read: kit reads the repo (how read); same by tree (another commit, the same tree: same), only the read ones count (a reported one not the same: named, shas.same still true); an old live line: machine null, reported",
        o1.text() == format!("任務 #{v} 的 live（win）改成：{p}")
            && o2.at("shas.live").is(&format!(r#"[{{"machine":"{hn}","kind":"git","sha":"{p}","tree":"{ht}","from":null,"how":"read","same":true}},{{"machine":"win","kind":"git","sha":"{p}","tree":"{ht}","from":null,"how":"reported","same":true}}]"#))
            && o2.at("shas.same").t()
            && line(o3.text(), &format!("送審：{h7}　審查 OK：{h7}　實際裝的：{hn} {p7}、win {p7}（回報）（三個一樣）"))
            && ms == [(hn.clone(), true), ("win".to_string(), true), ("mac".to_string(), false)]
            && o4.at("shas.live").arr().iter().all(|l| matches!(l.at("same"), J::Bool(_)))
            && o4.at("shas.same").t()
            && o5.has("（送審和審查一樣；mac 裝的不一樣）")
            && o6.at("shas.live").is(&format!(r#"[{{"machine":null,"kind":"git","sha":"{h}","tree":null,"from":null,"how":"reported","same":false}}]"#)),
        &[&o1, &format!("{o2:?}"), &o3, &o5, &format!("{o6:?}")],
    );
    t.w(&w.join("a.txt"), "x\n");
    t.git(&w, &["add", "a.txt"]);
    t.git(&w, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "main"]);
    let q = t.git(&w, &["rev-parse", "HEAD"]);
    let qt = t.git(&w, &["rev-parse", "HEAD^{tree}"]);
    let y = new_id(t, &["squash"]);
    tk(t, &["set", &y, "sent", &h]);
    tk(t, &["set", &y, "reviewed", &h]);
    tk(t, &["set", &y, "live", &q, "--from", &h, "--machine", "main"]);
    tk(t, &["set", &y, "live", &q, "--machine", "other"]);
    let o1 = show(t, &y);
    let o2 = tk(t, &["set", &y, "sent", &q, "--from", &h]);
    let lv = o1.at("shas.live");
    t.check(
        "live --from: squashed into main (another commit, another tree): the PR head it came from compared, same; without --from: its own tree, not the same; --from not on live: usage",
        lv.arr().len() == 2
            && lv.at("0.machine").is_s("main") && lv.at("0.sha").is_s(&q) && lv.at("0.tree").is_s(&qt) && lv.at("0.from").is_s(&h) && lv.at("0.same").t()
            && lv.at("1.machine").is_s("other") && lv.at("1.sha").is_s(&q) && lv.at("1.tree").is_s(&qt) && lv.at("1.from").null() && lv.at("1.same").f()
            && o1.at("shas.ok").t()
            && o2.rc != 0
            && o2.has("只給 live"),
        &[&format!("{o1:?}"), &o2],
    );
    t.w(&w.join("b.txt"), "y\n");
    let fh = hex(&kit_rs::sha::sha256(b"x\n"))[..8].to_string();
    let a_txt = w.join("a.txt").to_string_lossy().into_owned();
    let z = new_id(t, &["主機腳本"]);
    tk(t, &["set", &z, "sent", "--file", &a_txt]);
    tk(t, &["set", &z, "reviewed", "--file", &a_txt]);
    let o1 = tk(t, &["set", &z, "live", "--file", &a_txt, "--machine", "s1"]);
    tk(t, &["set", &z, "live", "--file", &w.join("b.txt").to_string_lossy(), "--machine", "s2"]);
    tk(t, &["set", &z, "live", &h, "--machine", "s3"]);
    tk(t, &["set", &z, "live", "--read", &a_txt, "--machine", "s4"]);
    let o2 = show(t, &z);
    let o3 = tko(t, &["show", &z]);
    let o4 = tk(t, &["set", &z, "live", "--file", &w.join("nope").to_string_lossy()]);
    let o5 = tk(t, &["set", &z, "live", &h, "--file", &a_txt]);
    let s = o2.at("shas");
    let lv: Vec<(String, String, Option<String>, Option<bool>)> = s
        .at("live")
        .arr()
        .iter()
        .map(|l| (l.at("machine").s().to_string(), l.at("kind").s().to_string(), if l.at("tree").null() { None } else { Some(l.at("tree").s().to_string()) }, if l.at("same").null() { None } else { Some(l.at("same").t()) }))
        .collect();
    let want = vec![
        ("s1".to_string(), "file".to_string(), None, Some(true)),
        ("s2".to_string(), "file".to_string(), None, Some(false)),
        ("s3".to_string(), "git".to_string(), Some(ht.clone()), None),
        ("s4".to_string(), "file".to_string(), None, Some(true)),
    ];
    t.check(
        "set --file, --read a file: a file installed (a host script): sha256 first 8, kind file; same by hash with a reviewed file; another hash: not the same; kinds differ: null; a file not there: not_found; --file and a sha: usage",
        o1.text() == format!("任務 #{z} 的 live（s1）改成：file:{fh}")
            && s.at("sent").is_s(&fh)
            && s.at("sent_kind").is_s("file")
            && s.at("reviewed_kind").is_s("file")
            && s.at("ok").t()
            && lv == want
            && s.at("live").arr().iter().all(|l| l.at("tree").null() || l.at("tree").is_s(&ht))
            && s.at("live.0.sha").is_s(&fh)
            && s.at("live").each("how").iter().map(|x| x.s()).collect::<Vec<_>>() == ["reported", "reported", "reported", "read"]
            && s.at("same").t()
            && o3.has(&format!("實際裝的：s1 {}（回報）、s2 ", &fh[..7]))
            && o3.has("；s2 、s3 裝的不一樣）")
            && o4.rc != 0
            && o4.has("沒有這個檔")
            && o5.rc != 0,
        &[&o1, &format!("{o2:?}"), &o3, &o4, &o5],
    );
    let a = format!("abcdef12{}", "0".repeat(32)); // (#150-31: a review waited for by its whole sha)
    tt(t, "t7", &["act", &v, "等審查", "--wait", &format!("review:{a}")]);
    tk(t, &["set", &v, "live", &a]);
    t.kit(&["event", "review", &a, "ok"]);
    let o1 = show(t, &v);
    let s = o1.at("shas");
    let same: Vec<bool> = s.at("live").arr().iter().filter(|l| l.at("machine").is_s(&hn)).map(|l| l.at("same").t()).collect();
    t.check(
        "task act --wait review:<sha>: the sha sent; kit event review <sha> ok: the sha reviewed (no tree when git here does not know it: the shas compared)",
        s.at("sent").is_s(&a) && s.at("sent_tree").null() && s.at("reviewed").is_s(&a) && s.at("ok").t() && same == [true],
        &[&format!("{s:?}")],
    );
    tt(t, "t7", &["meet", &v, "--with", "dev,qa", "A 還是 B？"]);
    tt(t, "t7", &["say", &v, "--kind", "reply", "先 A"]);
    tt(t, "t7", &["say", &v, "--kind", "reply", "A，改 parser"]);
    let o1 = tko(t, &["meet", &v, "--step", "2", "--option", "A：改 parser", "--option", "B：重寫", "--recommend", "1", "--json"]);
    let o2 = tk(t, &["meet", &v, "--recommend", "3"]);
    let o3 = tk(t, &["meet", &v, "--step", "5"]);
    let o4 = tk(t, &["meet", &v, "--step", "3", "多的字"]);
    tk(t, &["meet", &v, "--step", "3"]);
    let o5 = show(t, &v);
    let o6 = tko(t, &["show", &v]);
    tk(t, &["meet", &v, "--close", "選 A"]);
    let o7 = show(t, &v);
    let o8 = tk(t, &["meet", &v, "--step", "4"]);
    let m = o5.at("meets.0");
    let mem = m.at("members");
    t.check(
        "task meet --step --option --recommend: on the open meeting; meets: step, members (replied, their last reply), options (recommended), conclusion; a bad one refused",
        o1.rc == 0
            && jp(&o1).is(&format!(r#"{{"id":{v},"meet":1}}"#))
            && o2.rc != 0
            && o2.has("沒有做法 3")
            && o3.rc != 0
            && o4.rc != 0
            && m.at("step").is_n(3.0)
            && mem.arr().len() == 2
            && mem.at("0.agent").is_s("dev") && mem.at("0.replied").t() && mem.at("0.text").is_s("A，改 parser")
            && mem.at("1.agent").is_s("qa") && mem.at("1.replied").f() && mem.at("1.text").null()
            && mem.at("0.at").n() > 1e12
            && mem.at("1.at").null()
            && m.at("options").is(r#"[{"n":1,"text":"A：改 parser","recommended":true},{"n":2,"text":"B：重寫","recommended":false}]"#)
            && m.at("conclusion").null()
            && line(o6.text(), "  做法 1：A：改 parser（主管建議）")
            && o6.has("回了 1/2；第 3 步）")
            && o7.at("meets.0.conclusion").is_s("選 A")
            && o8.rc != 0
            && o8.has("沒有開著的會議"),
        &[&o1, &o2, &format!("{m:?}"), &o6, &o8],
    );
    // (#492) --close --meet K: that meeting, the newer one left open (app-ci closing the one it opened for a step)
    let w2 = new_id(t, &["兩場會議"]);
    tt(t, "t7", &["meet", &w2, "--with", "dev", "第一場"]);
    tt(t, "t7", &["meet", &w2, "--with", "qa", "第二場"]);
    let q1 = tk(t, &["meet", &w2, "--close", "--meet", "1", "收第一場"]);
    let q2 = show(t, &w2);
    let q3 = tk(t, &["meet", &w2, "--close", "--meet", "1", "又一次"]);
    let q4 = tk(t, &["meet", &w2, "--close", "--meet", "x", "不是數字"]);
    let q5 = tk(t, &["meet", &w2, "--meet", "2", "沒有 --close"]);
    tk(t, &["meet", &w2, "--close", "收第二場"]);
    let q6 = show(t, &w2);
    t.check(
        "task meet --close --meet K: meeting K concluded, the newer one still open; K closed already: not_found; not a number, without --close: refused",
        q1.rc == 0
            && q1.has("會議 #1 的結論：收第一場")
            && q2.at("meets.0.conclusion").is_s("收第一場")
            && q2.at("meets.1.conclusion").null()
            && q3.rc != 0
            && q3.has("沒有開著的會議 #1")
            && q4.rc != 0
            && q5.rc != 0
            && q6.at("meets.1.conclusion").is_s("收第二場"),
        &[&q1, &format!("{q2:?}"), &q3, &q4, &q5],
    );
    tt(t, "t7", &["take", &v]);
    tt(t, "t7", &["act", &v, "先做的"]);
    tt(t, "t7", &["act", &v, "後面的", "--after", "2"]);
    let o1 = tto(t, "t7", &["page"]).text().replace('\u{1f}', "|");
    t.check(
        "task page (kit note --page): this tab's actions with their state, done ones too",
        ["1|doing|等審查|", "2|doing|先做的|", "3|todo|後面的|"].iter().all(|s| o1.lines().any(|l| l.starts_with(&format!("{v}|{s}")))),
        &[&o1],
    );
    // ---------- queued messages: one key a thing (the newest replaces it), one message for the actions an event wakes in one tab, the time it was sent; dropped when done (kit 0.32.1, kit api 1.47) ----------
    let rh = x.tk.join("rawhc");
    script(t, &rh.join("hc"), &format!("#!/bin/sh\ncase \"$*\" in *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" >> \"{}/log\"\necho \"{{\\\"queued\\\":true}}\"\n", rh.display()));
    let rlog = rh.join("log");
    let m = new_id(t, &["排隊", "--channel", "tq"]);
    tt(t, "t7", &["take", &m]);
    tk(t, &["act", &m, "合併", "--agent", "dev", "--wait", "ci:aaaa1110"]);
    tk(t, &["act", &m, "部署", "--agent", "dev", "--wait", "ci:aaaa1110"]);
    tk(t, &["act", &m, "通知大家這一版已經裝好了，順便看各台的版本有沒有一樣，不一樣的記在卡上，再找那一台的格問原因", "--agent", "qa", "--wait", "ci:aaaa1110"]);
    t.w(&rlog, "");
    let out = pk(t, &rh, false, &["event", "ci", "aaaa1110", "fail", "--json"]);
    let rl = lines_of(&rlog);
    let mt: Vec<String> = jp(&out).at("matched").arr().iter().map(|e| format!("{}:{}:{}", e.at("k").n(), e.at("tab").s(), e.at("sent").t())).collect();
    let pre = format!("send --json --queue --key task:{m}:event:ci:aaaa1110 --ttl 21600 t7 ");
    let post = format!(" [#tq #{m}] 等的事到了：ci aaaa111 紅 → 行動 #1：合併；#2：部署");
    let post8 = format!(" [#tq #{m}] 等的事到了：ci aaaa111 紅 → 行動 #3：通知大家這一版已經裝好了，順便看各台的版…（kit task show {m} --act 3）");
    t.check(
        "event: the actions it wakes in one tab: one message (the key of the event, 6 hours at most), HH:MM in front; each still in matched; a long text its first 20 characters and where the rest is",
        mt == ["1:t7:true", "2:t7:true", "3:t8:true"]
            && rl.iter().filter(|l| l.starts_with("send ")).count() == 2
            && rl.iter().any(|l| l.strip_prefix(&pre).and_then(|r| r.strip_suffix(&post)).is_some_and(hhmm))
            && rl.iter().any(|l| l.strip_suffix(&post8).is_some_and(|b| b.len() >= 9 && hhmm(&b[b.len() - 5..]) && b[..b.len() - 5].ends_with(" t8 ")))
            && lines_of(&x.card(&m)).iter().any(|l| l.contains("\tnotice\t\t") && l.ends_with("\t事件：ci aaaa111 紅 → 叫醒 dev（行動 1、2）\tdev")),
        &[&out, &rl.join("\n")],
    );
    // (#952) one event wakes two cards: each notice sends its tab to its own card
    let long = "通知大家這一版已經裝好了，順便看各台的版本有沒有一樣，不一樣的記在卡上，再找那一台的格問原因";
    let two = ["先開的", "後開的"].map(|n| new_id(t, &[n, "--channel", "tq"]));
    for c in &two {
        tk(t, &["act", c, long, "--agent", "qa", "--wait", "on:two-cards"]);
    }
    t.w(&rlog, "");
    pk(t, &rh, false, &["event", "on", "two-cards", "done", "--json"]);
    let rl = lines_of(&rlog);
    t.check(
        "event: two cards woken at once: each notice says where its own card's action is (#952)",
        rl.iter().filter(|l| l.starts_with("send ")).count() == 2
            && two.iter().all(|c| rl.iter().any(|l| l.contains(&format!("[#tq #{c}]")) && l.ends_with(&format!("（kit task show {c} --act 1）")))),
        &[&rl.join("\n")],
    );
    t.w(&rlog, "");
    pk(t, &rh, true, &["task", "act", &m, "1", "done", "--proof", "測過#1"]);
    let o1 = t.read(&rlog);
    t.w(&rlog, "");
    pk(t, &rh, true, &["task", "done", &m, "好", "--proof", "測過#1", "--all"]);
    let o2 = t.read(&rlog);
    t.check(
        "act done: its key dropped from the queue of the tab it was given to, no other of the card (#1150: 38 tabs, 40 s); card done: its patrol, actions, events in each",
        !o1.contains(":event:")
            && line(&o1, &format!("unqueue t7 --key task:{m}:act:1"))
            && !o1.contains("unqueue t8 ")
            && line(&o2, &format!("unqueue t7 --key task:{m}:patrol"))
            && line(&o2, &format!("unqueue t8 --key task:{m}:act:3"))
            && line(&o2, &format!("unqueue t7 --key task:{m}:event:ci:aaaa1110")),
        &[&o1, &o2],
    );
    let w9 = new_id(t, &["兩個等", "--channel", "tq"]);
    tt(t, "t7", &["take", &w9]);
    tk(t, &["act", &w9, "甲", "--agent", "dev", "--wait", "ci:dddd4440"]);
    tk(t, &["act", &w9, "乙", "--agent", "dev", "--wait", "on:twokeys"]);
    pk(t, &rh, true, &["event", "ci", "dddd4440", "ok"]);
    pk(t, &rh, true, &["event", "on", "twokeys", "done"]);
    t.w(&rlog, "");
    // (2>&1 >/dev/null in the old script, stderr alone: here 2>&1; stdout says nothing of awk either)
    let e9 = pk(t, &rh, true, &["task", "done", &w9, "好", "--proof", "測過#1", "--all"]);
    let o9 = t.read(&rlog);
    t.check(
        "card done, two waits (two event keys, one a line): each woken key dropped, no awk error (macOS awk: no newline in -v; #51 12/9)",
        line(&o9, &format!("unqueue t7 --key task:{w9}:event:ci:dddd4440")) && line(&o9, &format!("unqueue t7 --key task:{w9}:event:on:twokeys")) && !e9.has("awk"),
        &[&o9, &e9],
    );
    let v = new_id(t, &["等完整 sha", "--channel", "tq"]);
    tt(t, "t7", &["take", &v]);
    tk(t, &["act", &v, "合併", "--agent", "dev", "--wait", "ci:cccc333"]);
    pk(t, &rh, true, &["event", "ci", "cccc3330ffff", "fail"]);
    t.w(&rlog, "");
    pk(t, &rh, true, &["task", "act", &v, "1", "done", "--proof", "測過#1"]);
    let o3 = t.read(&rlog);
    t.check(
        "act done: the wake of what it waited for, still queued, dropped too (the key as the event had it: the whole sha); one another action not done still waits for: kept (above)",
        line(&o3, &format!("unqueue t7 --key task:{v}:event:ci:cccc3330ffff")),
        &[&o3],
    );
    // a meeting closed (--close, or a split made by act --agent): its question still queued for the members dropped (t1cy, #140: ten split meetings closed at once still asked six tabs each)
    let mm = new_id(t, &["會議撤回", "--channel", "tq"]);
    t.w(&rlog, "");
    t.env("HC_TERMINAL_ID", "t7");
    pk(t, &rh, true, &["task", "meet", &mm, "--with", "dev,qa", "誰做"]);
    let kp = format!("--key task:{mm}:");
    let mk = lines_of(&rlog)
        .iter()
        .filter(|l| l.starts_with("send ") && l.contains(&kp))
        .find_map(|l| {
            let r = &l[l.rfind(&kp)? + "--key ".len()..];
            let k: String = r.chars().take_while(|c| !c.is_whitespace()).collect();
            Some(k)
        })
        .unwrap_or_default();
    t.w(&rlog, "");
    pk(t, &rh, true, &["task", "meet", &mm, "--close", "dev 做"]);
    t.unenv("HC_TERMINAL_ID");
    let o3 = t.read(&rlog);
    t.check(
        "meet --close: the meeting's question still queued dropped (hc unqueue under the key it was sent with)",
        !mk.is_empty() && o3.lines().any(|l| l.strip_prefix("unqueue ").and_then(|r| r.split_once(' ')).is_some_and(|(tab, r)| !tab.is_empty() && r == format!("--key {mk}"))),
        &[&mk, &o3],
    );
    let n = new_id(t, &["沒動", "--channel", "tq"]);
    tt(t, "t7", &["take", &n]);
    set_times(&x.card(&n), now() - 10800);
    t.w(&rlog, "");
    pk(t, &rh, true, &["office", "patrol", "--nudge"]);
    let nh = x.tk.join("nohc");
    script(t, &nh.join("hc"), &format!("#!/bin/sh\ncase \"$*\" in *--help) [ \"$1\" = send ] && exit 0; exit 2;; esac\nprintf \"%s\\n\" \"$*\" >> \"{}/log\"\necho \"{{\\\"queued\\\":true}}\"\n", nh.display()));
    t.w(&nh.join("log"), "");
    pk(t, &nh, true, &["task", "say", &n, "再一次"]);
    pk(t, &nh, true, &["task", "done", &n, "x", "--proof", "測過#1"]);
    let rl = lines_of(&rlog);
    let nl = lines_of(&nh.join("log"));
    let pre = format!("send --json --queue --key task:{n}:patrol --ttl 7200 t7 ");
    let mid = format!(" [#tq #{n}] 巡邏：");
    t.check(
        "patrol: task:N:patrol, the idle window as its ttl; an hc without --ttl, unqueue: neither used",
        rl.iter().any(|l| l.strip_prefix(&pre).is_some_and(|r| r.len() > 5 && r.is_char_boundary(5) && hhmm(&r[..5]) && r[5..].starts_with(&mid)))
            && !nl.iter().any(|l| l.contains("--ttl") || l.starts_with("unqueue"))
            && nl.iter().any(|l| l.starts_with(&format!("send --json --queue --key task:{n}:"))),
        &[&rl.join("\n"), &nl.join("\n")],
    );
    // ---------- act N K alone (digits only): an error, not a new action "K" (kit 0.32.1) ----------
    let g = new_id(t, &["數字"]);
    tk(t, &["act", &g, "一"]);
    let n0 = wc_l(&x.card(&g));
    let e1 = tk(t, &["act", &g, "1"]);
    let e2 = tk(t, &["act", &g, "7"]);
    t.check(
        "act N K (an action there): usage, says act N K done / --wait; digits not an action: usage; nothing written",
        e1.rc != 0 && e2.rc != 0 && e1.has(&format!("行動 #1 已經有了：要標做完用 kit task act {g} 1 done")) && e2.has("只有數字（7）") && wc_l(&x.card(&g)) == n0,
        &[&e1, &e2],
    );
    // ---------- kit task check-commit: the commit message names a card not done (git's commit-msg hook; kit 0.32.1, api 1.49) ----------
    let c = new_id(t, &["commit 卡"]);
    let cc = show(t, &c).at("channel").s().to_string(); // (this repo's channel: my-repo, or one an earlier step set)
    let mf = |n: &str| x.tk.join(n).to_string_lossy().into_owned();
    t.w(Path::new(&mf("m1")), format!("fix x\n\nTask: {c}\n"));
    t.w(Path::new(&mf("m2")), "fix x\n# Task: 1\n");
    t.w(Path::new(&mf("m3")), "Merge branch 'x'\n");
    t.w(Path::new(&mf("m4")), "fix\n\nTask: 999\n");
    tk(t, &["act", &c, "一步"]);
    tk(t, &["act", &c, "1", "done", "--proof", "#1 測"]); // (an action done: its now says done, the card does not)
    let r1 = tk(t, &["check-commit", &mf("m1")]);
    let e2 = tk(t, &["check-commit", &mf("m2")]);
    let r3 = tk(t, &["check-commit", &mf("m3")]);
    let e4 = tk(t, &["check-commit", &mf("m4")]);
    t.env("KIT_CI", "1");
    let r5 = tk(t, &["check-commit", &mf("m2")]);
    t.unenv("KIT_CI");
    tk(t, &["done", &c, "好", "--proof", "測過#1"]);
    let e6 = tk(t, &["check-commit", &mf("m1")]);
    let e7 = tk(t, &["check-commit"]);
    let w2 = format!("沒有對到任務卡：先 kit task new \"…\" --channel {cc}");
    t.check(
        "task check-commit: Task: N of a card not done: ok; none (a comment not counted): refused, says how (this repo's channel); merge, KIT_CI=1: ok; no such card, a card done: refused",
        r1.rc == 0
            && e2.rc != 0
            && e2.text().find(&w2).is_some_and(|i| e2.text()[i + w2.len()..].contains("Task: N"))
            && r3.rc == 0
            && e4.rc != 0
            && e4.has("#999 不存在")
            && r5.rc == 0
            && e6.rc != 0
            && e6.has("已經做完了")
            && e7.rc != 0,
        &[&r1, &e2, &r3, &e4, &r5, &e6, &e7],
    );
    let c5 = new_id(t, &["commit 尾行"]);
    t.w(Path::new(&mf("m5")), format!("fix\n\nTask: {c5}\n\nCo-Authored-By: a <b@c>\n"));
    t.w(Path::new(&mf("m6")), format!("fix\n\nTask: {c5}\nCo-Authored-By: a <b@c>\n"));
    let e5 = tk(t, &["check-commit", &mf("m5")]);
    let r6 = tk(t, &["check-commit", &mf("m6")]);
    t.check(
        "task check-commit: Task: in its own paragraph (a blank line before Co-Authored-By) is no git trailer: refused, says put it in the last paragraph; with the trailers: ok (#211)",
        e5.rc != 0 && e5.has("最後一段") && r6.rc == 0,
        &[&e5, &r6],
    );
    // ---------- the cards a tab is on (kit task mine); its Stop hook: commits this round, no card; hc send names the card (kit task sendcheck: PreToolUse) (kit 0.32.1, api 1.50) ----------
    t.w(&x.conf.join("tabs/t50/tab.tsv"), "agent\tdev50\n");
    t.w(&x.conf.join("tabs/t51/tab.tsv"), "agent\tdev51\n");
    let d = new_id(t, &["送卡"]);
    let e = new_id(t, &["第二張"]);
    tt(t, "t51", &["take", &d]);
    let dc = show(t, &d).at("channel").s().to_string();
    let m1 = tt(t, "t51", &["mine"]);
    let m0 = tt(t, "t50", &["mine"]);
    let sk = |t: &mut Ctx, tab: &str, input: &str| -> Out {
        t.env("HC_TERMINAL_ID", tab);
        let o = t.kit_in(input, &["task", "stopcheck", "--hook"]);
        t.unenv("HC_TERMINAL_ID");
        o
    };
    let s1 = sk(t, "t50", r#"{"stop_hook_active":false}"#);
    std::thread::sleep(std::time::Duration::from_secs(1));
    commit(t, &w, &["這格的"]);
    commit(t, &w, &["別格的", "Herdr: m/t3"]);
    commit(t, &w, &["對到卡的", &format!("Task: {e}")]);
    let s2 = sk(t, "t50", r#"{"stop_hook_active":false}"#);
    let s3 = sk(t, "t50", r#"{"stop_hook_active":false}"#);
    commit(t, &w, &["又一個"]);
    let s4 = sk(t, "t50", r#"{"stop_hook_active":true}"#);
    commit(t, &w, &["有卡"]);
    sk(t, "t51", "{}");
    commit(t, &w, &["有卡 2"]);
    let s5 = sk(t, "t51", "{}");
    let j2 = jp(&s2);
    t.check(
        "task mine: the cards a tab is on (took, or an action of its own); stopcheck --hook: commits this round (one naming another tab, one with Task: N: not counted) and no card: blocks once; not again; stop_hook_active, a tab on a card: no block",
        m1.text() == format!("{d}\t{dc}\t送卡")
            && m0.text().is_empty()
            && s1.text().is_empty()
            && j2.at("decision").is_s("block")
            && j2.at("reason").s().contains("這一輪 commit 了 1 個")
            && j2.at("reason").s().contains("kit task take N")
            && s3.text().is_empty()
            && s4.text().is_empty()
            && s5.text().is_empty(),
        &[&m1, &m0, &s1, &s2, &s3, &s4, &s5],
    );
    // sc: the PreToolUse input of a Bash command to `kit task sendcheck --hook` (or codex-guard), in TAB
    let sc = |t: &mut Ctx, tab: &str, cmd: &str, guard: bool| -> Out {
        let input = format!(r#"{{"tool_name":"Bash","tool_input":{{"command":{},"description":"送","timeout":5000}}}}"#, js(cmd));
        t.env("HC_TERMINAL_ID", tab);
        let o = t.kit_in(&input, if guard { &["codex-guard"] } else { &["task", "sendcheck", "--hook"] });
        t.unenv("HC_TERMINAL_ID");
        o
    };
    let c1 = sc(t, "t51", r#"cd x && hc send --key k t2 "請修 x""#, false);
    let c2 = sc(t, "t50", "hc send t2 '幫我改'", false);
    let c3 = sc(t, "t51", &format!(r#"hc send t2 "[#{dc}] 收到""#), false);
    let c5 = sc(t, "t51", "git status", false);
    tk(t, &["act", &e, "做第二張", "--agent", "dev51"]);
    let c6 = sc(t, "t51", r#"hc send t2 "請修 x""#, false);
    let c7 = sc(t, "t51", &format!(r##"hc send t2 "#{e} 請修""##), false);
    let ui = J::Obj(vec![
        ("command".into(), J::Str(format!(r#"cd x && hc send --key k t2 "[#{dc} #{d}] 請修 x""#))),
        ("description".into(), J::Str("送".into())),
        ("timeout".into(), J::Num(5000.0)),
    ]);
    let j2 = jp(&c2);
    let r6 = jp(&c6).at("hookSpecificOutput.permissionDecisionReason").s().to_string();
    t.check(
        "task sendcheck --hook: hc send, the tab on one card: [#channel #N] put in front (updatedInput, the rest of the input kept); none: refused, take or open one; several: refused, listed; [#channel], #N, not hc send: nothing",
        jp(&c1).at("hookSpecificOutput.updatedInput").py_eq(&ui)
            && j2.at("hookSpecificOutput.permissionDecision").is_s("deny")
            && j2.at("hookSpecificOutput.permissionDecisionReason").s().contains("kit task take N")
            && c3.text().is_empty()
            && c5.text().is_empty()
            && r6.contains(&format!("#{d} 送卡"))
            && r6.contains(&format!("#{e} 第二張"))
            && c7.text().is_empty(),
        &[&c1, &c2, &c3, &c5, &c6, &c7],
    );
    let os = cut_file(&x.conf.join("office-sends.tsv"), &[2, 3]);
    t.check(
        "task sendcheck --hook: each tab's hc send logged for kit office metrics (own, auto: kit put it in front, deny; not hc send: nothing)",
        os == "t51\tauto\nt50\tdeny\nt51\town\nt51\tdeny\nt51\town",
        &[&os],
    );
    tk(t, &["act", &e, "1", "done", "--proof", "測過#1"]);
    let c8 = sc(t, "t51", r#"hc send t2 "請修 x""#, true);
    t.check(
        "codex-guard: hc send, one card: refused, told what to put in front (Codex cannot change the command)",
        jp(&c8).at("hookSpecificOutput.permissionDecisionReason").s().contains(&format!("[#{dc} #{d}]")),
        &[&c8],
    );
    // #286: a heavy job on the Mac without the lock and the efficiency cores
    let hv = |t: &mut Ctx, cmd: &str, os: &str| -> Out {
        t.env("KIT_UNAME", os);
        t.env("KIT_NCPU", "10");
        let o = sc(t, "t51", cmd, false);
        t.unenv("KIT_NCPU");
        t.unenv("KIT_UNAME");
        o
    };
    let deny = |o: &Out| jp(o).at("hookSpecificOutput.permissionDecision").is_s("deny");
    let why = |o: &Out| jp(o).at("hookSpecificOutput.permissionDecisionReason").s().to_string();
    let lock = "lockf -k ~/.cache/qt-app/mac-heavy.lock";
    let h1 = hv(t, "cargo build -j 2", "Darwin");
    let h2 = hv(t, "cd x && node tests/kit/run.js", "Darwin");
    let h3 = hv(t, &format!("{lock} cargo build"), "Darwin");
    let h4 = hv(t, &format!("{lock} taskpolicy -b cargo build -j 2"), "Darwin");
    let h5 = hv(t, r#"grep -n "cargo build" x"#, "Darwin");
    let h6 = hv(t, "cargo build", "Linux");
    t.check(
        "task sendcheck --hook on macOS: cargo build, node tests/, the lock without taskpolicy -b: refused, told the lock and taskpolicy -b; with both, named in a string, on Linux: nothing (#286)",
        [&h1, &h2, &h3].iter().all(|o| deny(o) && why(o).contains("taskpolicy -b")) && h4.text().is_empty() && h5.text().is_empty() && h6.text().is_empty(),
        &[&h1, &h2, &h3, &h4, &h5, &h6],
    );
    // #945 action 373: a Mac with 16 cores or more (the Mac Studio) builds without the lock
    t.env("KIT_UNAME", "Darwin");
    t.env("KIT_NCPU", "18");
    let h0 = sc(t, "t51", "cargo build -j 6", false);
    t.unenv("KIT_NCPU");
    t.unenv("KIT_UNAME");
    t.check("task sendcheck --hook on a Mac with 18 cores: cargo build without the lock: nothing (#945)", h0.text().is_empty(), &[&h0]);
    // #152: the three refused by mistake (12/12): a heredoc whose text names the lock, grep for it, ssh to the build machine; then the lock
    // with taskpolicy -b but a second job bare, and the whole suite over ssh on the build machine: a hint, not refused (#314)
    let h7 = hv(t, &format!("cat > /tmp/n.txt <<'EOF'\nkit task act 5 \"{lock} taskpolicy -b cargo build 再推\"\nbash tests/run.sh\nEOF"), "Darwin");
    let h8 = hv(t, r#"grep -n mac-heavy.lock ~/.claude/x.log; ps ax | grep "cargo build""#, "Darwin");
    let h9 = hv(t, "ssh home 'cd ~/k && bash tests/run.sh -j 2'", "Darwin");
    let h10 = hv(t, &format!("{lock} taskpolicy -b cargo build -j 2 && cargo test"), "Darwin");
    let h11 = hv(t, r#"ssh home 'ssh -o BatchMode=yes home-ci-appbuild "cd k && tests/run.sh -j 8"'"#, "Linux");
    t.check(
        "task sendcheck --hook on macOS: the lock named in a heredoc, grep's and ps's arguments, a job over ssh: nothing; a bare second job after the locked one: refused (#152)",
        h7.text().is_empty() && h8.text().is_empty() && h9.text().is_empty() && deny(&h10),
        &[&h7, &h8, &h9, &h10],
    );
    // t1h's review S3: bash -c, bash -lc, zsh -lc, sh -c "…": the string looked at too (one level); a job only named in it, or under the
    // lock and taskpolicy -b there: nothing
    let h16 = hv(t, r#"bash -c "cd rs && cargo build -j 2""#, "Darwin");
    let h17 = hv(t, "cd x; /bin/zsh -lc 'tests/run.sh rs'", "Darwin");
    let h18 = hv(t, r#"bash -c "echo cargo build""#, "Darwin");
    let h19 = hv(t, &format!("bash -lc '{lock} taskpolicy -b cargo build -j 2'"), "Darwin");
    t.check(
        "task sendcheck --hook on macOS: a job in bash -c's or zsh -lc's string: refused; only named there, or locked with taskpolicy -b: nothing (t1h's review S3)",
        deny(&h16) && deny(&h17) && h18.text().is_empty() && h19.text().is_empty(),
        &[&h16, &h17, &h18, &h19],
    );
    // t1h's review of c5d8a73: the string over several lines, -o NAME and --norc before -c: refused too; a line only naming the job: nothing
    let h20 = hv(t, "bash -c 'cd rs\ncargo build -j 2'", "Darwin");
    let h21 = hv(t, "bash -o pipefail -c 'cargo test | tee x'", "Darwin");
    let h22 = hv(t, r#"bash --norc -c "tests/run.sh rs""#, "Darwin");
    let h23 = hv(t, "bash -c 'echo hi\necho cargo build'", "Darwin");
    t.check(
        "task sendcheck --hook on macOS: bash -c's string over two lines, bash -o pipefail -c, bash --norc -c: refused; a second line that only names the job: nothing (t1h's review of c5d8a73)",
        deny(&h20) && deny(&h21) && deny(&h22) && h23.text().is_empty(),
        &[&h20, &h21, &h22, &h23],
    );
    // #314 action 116: a whole suite on the build machines (home-ci-appbuild, home-ci-qtdev, through ssh home too) not in ci-heavy run:
    // refused, told ci-heavy run --task <this tab's card>; one or two sections, ci-heavy run, cargo check, one test file: nothing
    let h12 = hv(t, "ssh home-ci-qtdev 'cd q && python -m pytest -n auto tests'", "Linux");
    let h13 = hv(t, r#"ssh home 'ssh home-ci-appbuild "cd k && tests/run.sh -j 2 rs-addrm place"'"#, "Darwin");
    let h14 = hv(t, r#"ssh home 'ssh home-ci-appbuild "cd k && ci-heavy run --task 5 -- tests/run.sh -j 2"'"#, "Darwin");
    let h15 = hv(t, "ssh home-ci-appbuild 'cd k/rs && cargo check -j 4 && bash tests/sh/rs.sh'", "Darwin");
    t.check(
        "task sendcheck --hook: tests/run.sh with no section, pytest -n over ssh on the build machines: refused, told ci-heavy run --task <the card>; two sections, in ci-heavy run, cargo check and one test file: nothing (#314 action 116)",
        [&h11, &h12].iter().all(|o| deny(o) && why(o).contains("ci-heavy run --task ")) && h13.text().is_empty() && h14.text().is_empty() && h15.text().is_empty(),
        &[&h11, &h12, &h13, &h14, &h15],
    );
    let i1 = sc(t, "t51", "cd /tmp && claude plugin install pyright-lsp@claude-plugins-official", false);
    let i2 = sc(t, "t51", "claude mcp add x -- npx y", false);
    let i5 = sc(t, "t51", "claude plugin marketplace add foo/bar", false);
    let i3 = sc(t, "t51", r#"grep -n "claude plugin install" ~/.claude/x.log"#, false);
    let i4 = sc(t, "t51", "omp skill install z", true);
    t.check(
        "task sendcheck --hook, codex-guard: claude plugin install, claude mcp add, omp skill install run as a command: refused, told the kit way; named inside a string (grep): nothing (#246)",
        [&i1, &i2, &i4, &i5].iter().all(|o| deny(o) && why(o).contains("kit collect")) && i3.text().is_empty(),
        &[&i1, &i2, &i3, &i4, &i5],
    );
    let _ = td;
}

// ---------- Windows: tests/ps/task3.ps1 ----------
/// the length of what base64 S decodes to (None: not base64)
fn b64_len(s: &str) -> Option<usize> {
    let ok = !s.is_empty() && s.len() % 4 == 0 && s.trim_end_matches('=').bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/');
    ok.then(|| s.len() / 4 * 3 - (s.len() - s.trim_end_matches('=').len()))
}
fn ps(t: &mut Ctx, x: &Tk) {
    let td = x.td.clone();
    let pd = x.conf.join("notes/pending");
    let dl = x.conf.join("decisions.log");
    let af = pd.join(".answered/f1");
    let keys = |j: &J| j.keys().join(",");
    // ---------- pending --fyi, an answer taken back within 10 seconds; the 3 shas on a card; a meeting's step, options, members (kit 0.32.0, kit api 1.46) ----------
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "f1", "--fyi", "看一下早報"]);
    let r1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "f2", "--fyi", "--sign", "兩個都給"]);
    let st = status(t);
    let p = st.at("pending").find_s("id", "f1").clone();
    let o1 = t.kit(&["pending"]);
    let j2 = jp(&t.kit_out(&["pending", "answer", "f1", "看過了", "--json"]));
    let r3 = t.kit_out(&["pending", "undo", "f1", "--json"]);
    let j3 = jp(&r3);
    let d = t.read(&dl);
    let dls: Vec<&str> = d.trim_end_matches('\n').split('\n').collect();
    let last2 = dls[dls.len().saturating_sub(2)..].iter().map(|l| l.split('\t').nth(3).unwrap_or("")).collect::<Vec<_>>().join("|");
    t.check(
        "pending add --fyi: a TAB fyi line, fyi true, 看就好 in the list (not with --sign); answer --json undo 10 s on; undo: back, 收回 in decisions.log",
        has(&pd.join("f1"), "\n\tfyi\n") && r1.rc != 0 && p.at("fyi").t() && o1.has("  看就好") && j2.at("undo").n() > 1e12 && r3.rc == 0 && j3.at("undone").is_s("看過了") && pd.join("f1").exists() && !af.exists() && last2 == "看過了|收回：看過了",
        &[&r1, &o1, &r3, &last2],
    );
    t.kit_out(&["pending", "answer", "f1", "好", "--json"]);
    let a = t.read(&af);
    let mut l: Vec<String> = a.split('\n').map(String::from).collect();
    l[0] = (now() - 11).to_string();
    t.w(&af, l.join("\n"));
    let r4 = t.kit_out(&["pending", "undo", "f1", "--json"]);
    let r5 = t.kit_out(&["pending", "undo", "nope", "--json"]);
    t.check("pending undo: after 10 s too-late; none answered: not_found", r4.rc != 0 && code(&r4) == "too-late" && r5.rc != 0 && code(&r5) == "not_found", &[&r4, &r5]);
    let u = new_id(t, &["送審"]);
    tk(t, &["set", &u, "sent", "ABCDEF1"]);
    tk(t, &["set", &u, "reviewed", "abcdef1234"]);
    let j1 = show(t, &u);
    tk(t, &["set", &u, "live", "1234567"]);
    let j2 = show(t, &u);
    let o2 = tk(t, &["show", &u]);
    let r3 = tk(t, &["set", &u, "live", "xyz"]);
    let r4 = tk(t, &["set", &u, "sent", "a", "b"]);
    t.check(
        "task set sent|reviewed|live: shas on the card (lowercase), ok when sent and reviewed agree, same when all three; 送審 line; not hex: usage",
        j1.at("shas.sent").is_s("abcdef1")
            && j1.at("shas.reviewed").is_s("abcdef1234")
            && j1.at("shas.live").arr().is_empty()
            && j1.at("shas.ok").t()
            && j1.at("shas.same").f()
            && j2.at("shas.same").f()
            && o2.has("送審：abcdef1　審查 OK：abcdef1　實際裝的：")
            && o2.has(" 1234567（回報）（送審和審查一樣；")
            && !j2.at("shas.live.0.machine").s().is_empty()
            && j2.at("shas.live.0.sha").is_s("1234567")
            && r3.rc != 0
            && r4.rc != 0,
        &[&o2, &r3, &r4],
    );
    tt(t, "t7", &["meet", &u, "--with", "dev,qa", "用哪個？"]);
    tt(t, "t7", &["say", &u, "--kind", "reply", "我選 A"]);
    let r1 = tk(t, &["meet", &u, "--step", "2", "--option", "A：改 parser", "--option", "B：重寫", "--recommend", "1"]);
    let r2 = tk(t, &["meet", &u, "--recommend", "3"]);
    let r3 = tk(t, &["meet", &u, "--step", "5"]);
    let j = show(t, &u);
    let m = j.at("meets.0");
    let o4 = tk(t, &["show", &u]);
    let tf = |b: bool| if b { "True" } else { "False" };
    let mem = m.at("members").arr().iter().map(|x| format!("{}:{}:{}", x.at("agent").s(), tf(x.at("replied").t()), x.at("text").s())).collect::<Vec<_>>().join("|");
    let opt = m.at("options").arr().iter().map(|x| format!("{}:{}:{}", x.at("n").n(), x.at("text").s(), tf(x.at("recommended").t()))).collect::<Vec<_>>().join("|");
    t.check(
        "task meet --step --option --recommend: on the open meeting; meets step, members (replied, its text), options, conclusion; text shows them",
        r1.rc == 0 && r2.rc != 0 && r3.rc != 0 && m.at("step").is_n(2.0) && mem == "dev:True:我選 A|qa:False:" && opt == "1:A：改 parser:True|2:B：重寫:False" && m.at("conclusion").null() && o4.has("（dev、qa；回了 1/2；第 2 步）") && o4.has("  做法 1：A：改 parser（主管建議）"),
        &[&r1, &r2, &r3, &mem, &opt, &o4],
    );
    // ---------- #234 screenshots on a card: act K done --shot, say --shot, kit task shot; #261 --wait ci:<sha>@next (kit 0.32.37, kit api 1.66) ----------
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    let u = new_id(t, &["附圖"]);
    tk(t, &["act", &u, "改畫面"]);
    let img = x.tk.join("shot a.png");
    t.w(&img, [0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x41, 0x42]);
    let bad = x.tk.join("bad.png");
    t.w(&bad, "not an image");
    let (imgs, bads) = (img.to_string_lossy().into_owned(), bad.to_string_lossy().into_owned());
    let r1 = tk(t, &["act", &u, "1", "done", "--proof", "看了截圖", "--shot", &imgs]);
    let o2 = tk(t, &["say", &u, "畫面", "--shot", &bads]);
    let r3 = tk(t, &["say", &u, "畫面", "--shot", &imgs]);
    let j = show(t, &u);
    let nm = j.at("shots.0.name").s().to_string();
    let b = t.kit_out(&["task", "shot", &u, &nm]);
    let pa = t.kit_out(&["task", "shot", &u, &nm, "--path"]);
    let r4 = tk(t, &["shot", &u, "../1.tsv"]);
    let o5 = tk(t, &["show", &u]);
    let nm_ok = nm.strip_suffix("-1-shot_a.png").is_some_and(|d| d.len() == 10 && d.bytes().all(|c| c.is_ascii_digit()));
    t.check(
        "#234 act K done --shot, say --shot: kept under <N>.shots, shots in show --json (act null for a say); not an image: usage; task shot: base64 of the bytes, --path; a traversal: refused; show lists 截圖：",
        r1.rc == 0
            && o2.rc != 0
            && o2.has("--shot 不是圖檔")
            && r3.rc == 0
            && j.at("shots").arr().len() == 2
            && nm_ok
            && j.at("shots.0.act").is_n(1.0)
            && j.at("shots.1.act").null()
            && j.at("shots.1.bytes").is_n(10.0)
            && keys(j.at("shots.0")) == "name,at,act,by,bytes"
            && b64_len(b.text().trim()) == Some(10)
            && Path::new(pa.text().trim()).is_file()
            && r4.rc != 0
            && o5.has(&format!("  截圖：{nm}")),
        &[&r1, &o2, &r3, &format!("{j:?}"), &b, &pa, &r4, &o5],
    );
    t.kit(&["event", "ci", "abc1234", "fail"]);
    let o6 = tk(t, &["act", &u, "等下一次", "--wait", "ci:abc1234@next"]);
    let met = |t: &Ctx, ex: Option<&str>| t.read(&x.card(&u)).split('\n').filter(|l| { let c: Vec<&str> = l.split('\t').collect(); c.len() >= 6 && c[1] == "met" && ex.is_none_or(|e| c[5] == e) }).count();
    let m1 = met(t, None);
    t.kit(&["event", "ci", "abc1234", "ok"]);
    let m2 = met(t, Some("2|ok"));
    t.check("#261 --wait ci:<sha>@next: the red before not counted; met by the next result", o6.has("等下一次結果（之前的不算）") && m1 == 0 && m2 == 1, &[&o6, &m1, &m2]);
    // ---------- #259: jay's 通過 on a card's 驗收 closes it, its open actions not his moved to 「#N 的後續：…」; patrol asks the tab of an old 要你做 with no way to do it (kit 0.32.39) ----------
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    let u = new_id(t, &["要驗收的卡", "--channel", "ops"]);
    t.hc_on();
    tk(t, &["act", &u, "部署", "--agent", "dev", "--wait", "ci:def5678"]);
    t.hc_off();
    tk(t, &["act", &u, "站長自己看"]);
    t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "va", "--task", &u, "驗收：要驗收的卡", "--choice", "通過", "--choice", "要改"]);
    t.hc_on();
    let o1 = t.kit(&["pending", "answer", "va", "通過"]);
    t.hc_off();
    let j1 = show(t, &u);
    let m = (u.parse::<u64>().unwrap() + 1).to_string();
    let j2 = show(t, &m);
    let j2a = j2.at("acts");
    t.check("#259 驗收 通過: said where the open action went, the card done", o1.has(&format!("#{u} 站長驗收通過，收卡了；還沒做完的 1 項搬到 #{m}")) && j1.at("state").is_s("done"), &[&o1]);
    t.check(
        "#259 驗收 通過: 「#N 的後續：…」 in the same channel, not for jay",
        j2.at("title").is_s(&format!("#{u} 的後續：要驗收的卡")) && j2.at("channel").is_s("ops") && j2.at("for_you").is_s("none"),
        &[&format!("{j2:?}")],
    );
    t.check(
        "#259 驗收 通過: dev's open action moved with its wait (jay's not moved)",
        j2a.arr().len() == 1 && j2a.at("0.agent").is_s("dev") && j2a.at("0.wait.key").is_s("def5678"),
        &[&format!("{j2a:?}")],
    );
    let old = now() - 90000;
    t.w(&pd.join("ho"), format!("\n\n\n{old}\n要你做：把金鑰放進去\n\nt7\n\n做好了\n"));
    t.w(&pd.join("hl"), format!("\n\n\n{old}\n要你做：打開 https://x.example/a\n\nt7\n\n做好了\n"));
    t.hc_on();
    let o2 = t.kit(&["office", "patrol"]);
    let o3 = t.kit(&["office", "patrol"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "#259 patrol: an old 要你做 with no way to do it: its tab told once a day; one with a link: not",
        o2.has("題目 ho 沒寫怎麼做：提醒了 t7") && !o2.has("題目 hl") && !o3.has("沒寫怎麼做") && l.iter().filter(|x| x.contains("題目 ho『要你做：把金鑰放進去』站長不知道怎麼做")).count() == 1,
        &[&o2, &o3, &l.join("\n")],
    );
    // ---------- 0.32.42: a question on card N carries that card's title and channel in kit pending --json (#283) ----------
    let u = new_id(t, &["手機上的卡", "--channel", "ops"]);
    t.kit(&["pending", "add", "--keep", "--id", "tt283", "--task", &u, "要你同意：手機上看得到卡名", "--choice", "可以", "--choice", "不行"]);
    let pj = jp(&t.kit_out(&["pending", "--json"]));
    let p283: Vec<&J> = pj.at("pending").arr().iter().filter(|p| p.at("id").is_s("tt283")).collect();
    t.check(
        "#283 pending --json: task_title and task_channel from its card",
        p283.len() == 1 && p283[0].at("task").is_n(u.parse().unwrap()) && p283[0].at("task_title").is_s("手機上的卡") && p283[0].at("task_channel").is_s("ops"),
        &[&format!("{p283:?}")],
    );
    let o1 = at(t, "t9", &["pending", "add", "--keep", "--id", "nt1", "要你決定：沒說哪張卡", "--choice", "好"]); // (only a cell must say which card)
    let r2 = t.kit(&["pending", "add", "--keep", "--id", "nt2", "--no-task", "整台機器的事", "要你決定：整台的", "--choice", "好"]);
    let o3 = t.kit(&["pending"]);
    t.check(
        "pending add for jay with no card: refused (--task / --no-task); --task: posted, #N 卡名： in kit pending; --no-task: posted, its why shown",
        o1.rc != 0 && o1.has("--task <卡號>") && !pd.join("nt1").exists() && r2.rc == 0 && o3.has(&format!("tt283：#{u} 手機上的卡：要你同意：手機上看得到卡名（")) && o3.has("  沒有卡：整台機器的事"),
        &[&o1, &r2, &o3],
    );
    let _ = td;
}
