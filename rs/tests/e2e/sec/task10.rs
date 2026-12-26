//! kit task, continued from task9 (tests/sh/task10.sh): for_you on each card and patrol's auto-close (#259); screenshots on a
//! card, here and on far cards (#234); --wait ci:<sha> on a rerun, ci:<sha>@next (#261).
#[path = "../task_env.rs"]
mod task_env;
#[path = "../task_sh.rs"]
mod task_sh;
use crate::ctx::Ctx;
use std::path::Path;
use task_env::*;
use task_sh::*;

/// base64 --decode
fn unb64(s: &str) -> Vec<u8> {
    let v = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let d: Vec<u32> = s.bytes().filter_map(v).collect();
    let mut o = Vec::new();
    for c in d.chunks(4) {
        let n = c.iter().enumerate().fold(0u32, |a, (i, x)| a | x << (18 - 6 * i));
        o.extend_from_slice(&n.to_be_bytes()[1..c.len()]);
    }
    o
}
/// sed "s|PRE||" (the first on each line)
fn drop_first(s: &str, pre: &str) -> String {
    s.lines().map(|l| l.replacen(pre, "", 1)).collect::<Vec<_>>().join("\n")
}
/// the names in a folder, sorted (ls)
fn ls(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    v.sort();
    v
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only before (Linux, Mac): its fake hc programs are sh");
    }
    let x = task_setup(t);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // ---------- #259: for_you on each card; patrol closes an internal card whose actions all finished 2 hours ago ----------
    let fy = t.dir().join("fy259");
    let (fc, fw) = (fy.join("conf"), fy.join("w"));
    fresh(&fy);
    std::fs::create_dir_all(fc.join("notes/tasks")).unwrap();
    let n = now();
    sub(t, &x, &fc, &fw, true);
    kt(t, "t1", &["task", "new", "內部修"]);
    t.kit(&["task", "new", "站長開的"]);
    kt(t, "t1", &["task", "new", "--by-owner", "App 開的"]);
    kt(t, "t1", &["office", "say", "--by-owner", "手機說的"]);
    kt(t, "t1", &["task", "new", "要問"]);
    kt(t, "t1", &["pending", "add", "--keep", "--id", "q5", "--task", "5", "要不要上線", "--choice", "要"]);
    kt(t, "t1", &["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v5", "--task", "5", "驗收：看第五張", "--choice", "通過"]);
    kt(t, "t1", &["task", "new", "做好了"]);
    kt(t, "t1", &["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v6", "--task", "6", "驗收：看一下", "--choice", "通過", "--choice", "要改"]);
    kt(t, "t1", &["task", "new", "只通知"]);
    kt(t, "t1", &["pending", "add", "--keep", "--fyi", "--id", "f7", "--task", "7", "知道一下"]);
    t.kit(&["event", "ci", "abc1234", "fail", "--channel", "ops"]);
    let mut b = Buf::default();
    let j = jp(&t.kit_out(&["task", "list", "--json"]));
    b.s(&j.at("tasks").arr().iter().map(|c| format!("{}:{}:{}", c.at("id").n() as i64, py(c.at("for_you")), py(c.at("for_you_why")))).collect::<Vec<_>>().join(" "));
    let j = jp(&t.kit_out(&["task", "show", "5", "--json"]));
    let k: Vec<String> = j.keys().into_iter().filter(|k| k != "level").collect();
    b.s(&format!("{} {} {}", py(j.at("for_you")), py(j.at("for_you_why")), k.get(19..22.min(k.len())).unwrap_or(&[]).join(",")));
    for l in t.kit_out(&["task", "list"]).lines() {
        b.s(l.split('（').next().unwrap_or(""));
    }
    let d = |f: u32, title: &str, at: i64, proof: &str| {
        let s = format!("{}\tnew\t\tt1\t{title}\t\n{}\ttake\t\tt1\t\t\n{}\tact\t\tt1\t修好\t|\n{at}\tactdone\t\tt1\t修好\t1\t{proof}\n", n - 20000, n - 20000, n - 20000);
        std::fs::write(fc.join(format!("notes/tasks/{f}.tsv")), s).unwrap();
    };
    let app = |f: u32, s: String| {
        let p = fc.join(format!("notes/tasks/{f}.tsv"));
        std::fs::write(&p, rd(&p) + &s).unwrap();
    };
    d(11, "收這張", n - 7300, "abc1234 CI 綠，跑了 tests/sh/task.sh 的這一段看到全過，一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十");
    app(11, format!("{}\tact\t\tt1\t再驗\t|\n{}\tactdone\t\tt1\t再驗\t2\t#7 合併\n", n - 9000, n - 9000));
    d(12, "有驗證", n - 7300, "#3 過");
    app(12, format!("{}\tset\t\tt1\t跑 api.sh\tverify\n", n - 20000));
    d(13, "有題", n - 7300, "#3 過");
    kt(t, "t1", &["pending", "add", "--keep", "--fyi", "--id", "f13", "--task", "13", "順便說"]);
    d(14, "才一小時", n - 3600, "#3 過");
    d(15, "站長的", n - 7300, "#3 過");
    let p15 = fc.join("notes/tasks/15.tsv");
    std::fs::write(&p15, rd(&p15).lines().map(|l| format!("{}\n", l.replacen("\tnew\t\tt1\t", "\tnew\t\t\t", 1))).collect::<String>()).unwrap();
    x.log_clear();
    let p1 = t.kit(&["office", "patrol"]).text().to_string();
    for l in p1.lines().filter(|l| l.contains("自動收")) {
        b.s(l);
    }
    let fyhc = hc_text(t);
    // (#150 action 22) the ones autodone leaves: the taker told to close it, once
    let p2 = t.kit(&["office", "patrol"]).text().to_string();
    let cu: String = (12..=15).map(|f| format!("#{f} {}\n", rd(&fc.join(format!("notes/tasks/{f}.tsv"))).matches("巡邏：行動都做完 2 小時了").count())).collect();
    for f in 11..=15 {
        let j = jp(&t.kit_out(&["task", "show", &f.to_string(), "--json"]));
        b.s(&format!("#{f} {} {}", py(j.at("state")), py(j.at("proof"))));
    }
    for l in rd(&fc.join("notes/tasks/11.tsv")).lines().filter(|l| l.contains("\tdone\t")) {
        b.s(&cut(l, &[2, 5, 6]));
    }
    // (#693) status --json gives the newest 30, and every older one that is the user's
    for f in 101..=131 {
        std::fs::write(fc.join(format!("notes/tasks/{f}.tsv")), format!("{n}\tnew\t\tt1\t內部 {f}\t\n")).unwrap();
    }
    // (#693) and 131 with 60 acts, all done but 2 and 30: those two and the latest 48 done, how many more were done
    let a60: String = (1..=60).map(|_| format!("{n}\tact\t\tt1\t一步\t|\n")).chain((1..=60).filter(|k| ![2, 30].contains(k)).map(|k| format!("{n}\tactdone\t\tt1\t一步\t{k}\t#1 過\n"))).collect();
    app(131, a60);
    let j = jp(&t.kit_out(&["status", "--json", "--lite"]));
    let c131 = j.at("tasks").arr().iter().find(|c| c.at("id").n() as i64 == 131).unwrap();
    let k131: Vec<i64> = c131.at("acts").arr().iter().map(|a| a.at("k").n() as i64).collect();
    let more = (c131.at("acts_more").n() as i64, jp(&t.kit_out(&["task", "show", "131", "--json"])).at("acts").arr().len());
    let st30: Vec<i64> = j.at("tasks").arr().iter().map(|c| c.at("id").n() as i64).collect();
    back(t, &x);
    t.check(
        "status --json: 30 not done (the urgent #8, then the newest), then the older ones for the user (asked, to accept, opened), no other (#693)",
        st30.len() == 36 && st30[..2] == [8, 131] && st30[29] == 103 && st30[30..] == [15, 6, 5, 4, 3, 2],
        &[&format!("{st30:?}")],
    );
    t.check(
        "status --json: a card of 60 acts gives 50, none of the not done left out, acts_more the rest; task show all 60 (#693)",
        k131.len() == 50 && k131[..3] == [2, 12, 13] && k131.contains(&30) && k131[49] == 60 && more == (10, 60),
        &[&format!("{k131:?} {more:?}")],
    );
    let fy1 = b.get();
    let l1 = fy1.lines().next().unwrap_or("");
    t.check(
        "for_you: an agent's card none, no tab/agent or --by-owner (task new, office say) opened, a question ask (counted, before 驗收), 驗收 accept, --fyi none, kit's event card none (#259)",
        l1 == "8:none:不用你做事 7:none:不用你做事 6:accept:要你驗收 5:ask:有 1 題要你答 4:opened:你開的 3:opened:你開的 2:opened:你開的 1:none:不用你做事",
        &[&fy1],
    );
    t.check("task show --json: for_you, for_you_why after stuck_you (#259)", fy1.lines().nth(1) == Some("ask 有 1 題要你答 stuck_you,for_you,for_you_why"), &[&fy1]);
    t.check(
        "task list: a card for you starts with why (#259)",
        has_line(&fy1, "【有 1 題要你答】#5 [new] 要問") && has_line(&fy1, "【要你驗收】#6 [new] 做好了") && has_line(&fy1, "【你開的】#2 [new] 站長開的") && has_line(&fy1, "#1 [new] 內部修"),
        &[&fy1],
    );
    t.check(
        "patrol: a card not for you, every action done 2 hours, no verify: done with the actions' proofs (cut) and 內部卡做完自動收; not with verify, an open question, done an hour ago, or yours; no one woken (#259)",
        grep_c(&fy1, "自動收了") == 1
            && has_line(&fy1, "#11 done 自動收：行動都做完 2 小時，#1 abc1234 CI 綠，跑了 tests/sh/task.sh 的這一段看到全過，一二三四五六七八九十一二三四五六七八…；#2 #7 合併")
            && ["#12 doing None", "#13 doing None", "#14 doing None", "#15 doing None"].iter().all(|l| has_line(&fy1, l))
            && fy1.lines().any(|l| l == "done\t內部卡做完自動收\t")
            && !fyhc.contains("#11"),
        &[&fy1, &fyhc],
    );
    t.check(
        "patrol: a doing card every action done 2 hours but kept (驗證, jay opened it): its taker told to close it once; not with an open question or done an hour ago (#150 action 22)",
        has_line(&p1, "任務 #12 行動都做完 2 小時：叫 t1 收卡")
            && has_line(&p1, "任務 #15 行動都做完 2 小時：叫 t1 收卡")
            && !p1.contains("任務 #13 行動") && !p1.contains("任務 #14 行動")
            && !p2.contains("行動都做完 2 小時：叫")
            && cu == "#12 1\n#13 0\n#14 0\n#15 1\n"
            && rd(&fc.join("notes/tasks/12.tsv")).contains("做完了就收卡（kit task done 12 "),
        &[&p1, &p2, &cu],
    );

    // ---------- #234 screenshots on a card ----------
    let ss = t.dir().join("shots");
    let img = ss.join("img");
    t.w(&img.join("a b.png"), b"\x89PNG\r\n\x1a\nshot-one");
    t.w(&img.join("c.GIF"), "GIF89a-two");
    t.w(&img.join("d.png"), "not an image");
    t.w(&img.join("e.txt"), "x");
    let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
    big.resize(8 + 5242880, 0);
    t.w(&img.join("big.png"), big);
    let (sc, sw) = (ss.join("c"), ss.join("w"));
    let i = img.to_string_lossy().to_string();
    let im = |f: &str| format!("{i}/{f}");
    let _ = std::fs::remove_dir_all(&sc);
    let _ = std::fs::remove_dir_all(&sw);
    t.w(&sc.join("tabs/t4/tab.tsv"), "agent\tdev\n");
    sub(t, &x, &sc, &sw, false);
    t.env("KIT_TAB", "t4");
    let mut b = Buf::default();
    t.kit(&["task", "new", "附圖"]);
    t.kit(&["task", "act", "1", "改畫面"]);
    t.kit(&["task", "act", "1", "再看"]);
    for f in ["d.png", "e.txt", "big.png"] {
        let o = t.kit(&["task", "act", "1", "1", "done", "--proof", "看了 /etc/hosts", "--shot", &im(f)]);
        b.s(&drop_first(o.text(), &format!("{i}/")));
        b.s(&format!("rc={}", o.rc));
    }
    let o = t.kit(&["task", "say", "1", "兩張", "--shot", &im("a b.png"), "--shot", &im("a b.png")]);
    b.s(&drop_first(o.text(), &format!("{i}/")));
    b.o(&t.kit(&["task", "act", "1", "新的", "--shot", &im("c.GIF")]));
    b.o(&t.kit(&["task", "act", "1", "2", "--shot", &im("c.GIF"), "--wait", "time:23:59"]));
    b.o(&t.kit(&["task", "act", "1", "1", "done", "--proof", "看了 /etc/hosts", "--shot", &im("a b.png"), "--shot", &im("c.GIF")]));
    b.o(&t.kit(&["task", "say", "1", "畫面這樣", "--shot", &im("a b.png")]));
    for l in t.kit_out(&["task", "show", "1"]).lines().filter(|l| l.starts_with("行動 #1") || l.contains("截圖") || l.contains("畫面這樣")) {
        b.s(l);
    }
    let j = jp(&t.kit_out(&["task", "show", "1", "--json"]));
    let shots: Vec<String> = j.at("shots").arr().iter().map(|s| format!("({}, {}, {}, {}, {})", pyr(s.at("name")), pyr(s.at("act")), pyr(s.at("by")), pyr(s.at("bytes")), if s.at("at").n() > 1e12 { "True" } else { "False" })).collect();
    let ex: Vec<String> = j.at("thread").arr().iter().filter(|e| e.at("kind").is_s("shot")).map(|e| pyr(e.at("extra"))).collect();
    b.s(&format!("[{}] [{}]", shots.join(", "), ex.join(", ")));
    let nm = j.at("shots.0.name").s().to_string();
    let a = std::fs::read(img.join("a b.png")).unwrap();
    let back64 = |o: &crate::ctx::Out| unb64(o.text()) == a;
    if back64(&t.kit_out(&["task", "shot", "1", &nm])) {
        b.s("base64 back");
    } else {
        b.s("- differ");
    }
    if back64(&t.kit_out(&["task", "shot", "1", &nm, "--base64"])) {
        b.s("--base64 back");
    } else {
        b.s("- differ");
    }
    if t.kit_out(&["task", "shot", "1", &nm, "--path"]).text() == sc.join("notes/tasks/1.shots").join(&nm).to_string_lossy() {
        b.s("--path here");
    }
    let o = t.kit(&["task", "shot", "1", "../1.tsv"]);
    b.o(&o);
    b.s(&format!("rc={}", o.rc));
    b.o(&t.kit(&["task", "shot", "1", "1-say-x.png"]));
    back(t, &x);
    let s1 = shn(&b.get());
    let want = "kit: --shot 不是圖檔（內容不是 png、jpg、webp、gif）：d.png
rc=1
kit: --shot 只收 png、jpg、jpeg、webp、gif 圖檔：e.txt
rc=1
kit: --shot 的圖最多 5 MB：big.png（5242888 bytes）
rc=1
kit: --shot 同一個檔名給了兩次：a_b.png
kit: --shot 只給 kit task act N K done 和 kit task say
kit: --shot 只給 kit task act N K done 和 kit task say
  這張卡還沒人接：記成 dev 接（做它的行動）
任務 #1 的行動 #1 做完了：改畫面
記在任務 #1 了
行動 #1：改畫面（dev，做完了，驗證過：看了 /etc/hosts）
  截圖：T-1-a_b.png
  截圖：T-1-c.GIF
  剛剛 dev：畫面這樣
    截圖：T-say-a_b.png
[('T-1-a_b.png', 1, 'dev', 16, True), ('T-1-c.GIF', 1, 'dev', 10, True), ('T-say-a_b.png', None, 'dev', 16, True)] ['1|16', '1|10', '|16']
base64 back
--base64 back
--path here
kit: 任務 #1 沒有這張截圖：../1.tsv
rc=1
kit: 任務 #1 沒有這張截圖：1-say-x.png";
    let nshots = ls(&sc.join("notes/tasks/1.shots")).len();
    t.check(
        "#234 --shot: refused (not an image, not png/jpg/webp/gif, over 5 MB, a name twice, not on a done or say); act K done and say keep each under <N>.shots with a shot line; show lists 截圖：; show --json shots; task shot --base64 (default) / --path; a traversal or a name not on the card: not_found",
        same(&s1, want) && nshots == 3,
        &[&s1, &nshots],
    );

    // far cards (tasks=): a fake hc whose exec --on store runs kit ($FARK) with the cards' config, its --env only; -i: stdin to it
    let fs = ss.join("fhc");
    t.w(&ss.join("far/tabs/t5/tab.tsv"), "agent\tdev5\n");
    t.w(&ss.join("far/office.conf"), "tasks=store\nmachine=far1\n");
    t.w(
        &fs.join("hc"),
        format!(
            "#!/bin/sh\nprintf \"%s\\n\" \"$*\" >> \"{f}/log\"\n[ \"$1\" = exec ] || {{ echo \"{{\\\"queued\\\":true}}\"; exit 0; }}\nshift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK KIT_SHOT_IN; i=\nwhile [ \"$1\" != -- ]; do case $1 in --env) export \"$2\"; shift 2;; -i) i=1; shift;; *) shift 2;; esac; done\nshift 2; [ -n \"$i\" ] || exec </dev/null; cd / && AGENTKIT_CONFIG=\"{c}\" exec $FARK \"$@\"\n",
            f = fs.display(),
            c = sc.display()
        ),
    );
    chmod_x(&fs.join("hc"));
    fresh(&sc);
    fresh(&sw);
    t.w(&fs.join("log"), "");
    sub(t, &x, &sc, &sw, false);
    t.kit(&["task", "new", "遠端附圖"]);
    t.kit(&["task", "act", "1", "一"]);
    t.kit(&["task", "act", "1", "二", "--agent", "far1/t5"]);
    t.env("AGENTKIT_CONFIG", ss.join("far"));
    t.env("HC_TERMINAL_ID", "t5");
    t.env("FARK", t.kit_rs());
    t.path_first(&[&fs]);
    let mut b = Buf::default();
    b.o(&t.kit(&["task", "act", "1", "2", "done", "--proof", "看了 /etc/hosts", "--shot", &im("a b.png")]));
    b.o(&t.kit(&["task", "say", "1", "遠端的圖", "--shot", &im("c.GIF")]));
    let o = t.kit(&["task", "say", "1", "不是圖", "--shot", &im("d.png")]);
    b.o(&o);
    b.s(&format!("rc={}", o.rc));
    let sd = sc.join("notes/tasks/1.shots");
    let names = ls(&sd);
    for f in &names {
        b.s(f);
    }
    for f in &names {
        let same_as = |p: &str| std::fs::read(sd.join(f)).ok() == std::fs::read(img.join(p)).ok();
        if f.ends_with("a_b.png") {
            b.s(if same_as("a b.png") { "a same there" } else { "differ" });
        } else if f.ends_with("c.GIF") {
            b.s(if same_as("c.GIF") { "c same there" } else { "differ" });
        }
    }
    let n1 = names.first().cloned().unwrap_or_default();
    if unb64(t.kit_out(&["task", "shot", "1", &n1]).text()) == a {
        b.s("shot back here");
    } else {
        b.s("- differ");
    }
    let pre = "exec --on store --timeout 60 -i --env KIT_TASKS_HERE=1 --env KIT_SHOT_IN=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 -- kit task act --shot a_b.png 1 2 done --proof";
    b.s(&rd(&fs.join("log")).lines().filter(|l| l.starts_with(pre)).count().to_string());
    // (#1097) a question's --shot the same way
    let q1 = t.kit(&["pending", "add", "--id", "fs1", "--task", "1", "驗收：遠端的題", "--how", "身分：t5；在哪：far1；跑了：全部", "--shot", &im("a b.png"), "--choice", "通過", "--choice", "要改"]);
    let q2 = t.kit(&["pending", "add", "--id", "fs2", "--task", "1", "不是圖", "--shot", &im("d.png"), "--choice", "好"]);
    let qp = rd(&sc.join("notes/pending/fs1"));
    let qn = qp.lines().find_map(|l| l.strip_prefix("\tshot\t")).unwrap_or("none").to_string();
    let qs = std::fs::read(sd.join(&qn)).ok() == std::fs::read(img.join("a b.png")).ok();
    let qo = !sc.join("notes/pending/fs2").exists();
    // (#693) two names in Chinese as long as each other, the same once kept: both there, each its own bytes, the second -2
    t.w(&img.join("畫面.png"), b"\x89PNG\r\n\x1a\nzh-one");
    t.w(&img.join("圖片.png"), b"\x89PNG\r\n\x1a\nzh-two");
    let z1 = t.kit(&["task", "say", "1", "遠端兩張中文", "--shot", &im("畫面.png"), "--shot", &im("圖片.png")]);
    if !ss.join("far/notes").is_dir() {
        b.s("nothing here");
    }
    t.unenv("HC_TERMINAL_ID");
    t.unenv("FARK");
    back(t, &x);
    sub(t, &x, &sc, &sw, false);
    t.env("KIT_TAB", "t4");
    let z2 = t.kit(&["task", "say", "1", "這台兩張中文", "--shot", &im("畫面.png"), "--shot", &im("圖片.png")]);
    back(t, &x);
    let zh: Vec<String> = ls(&sd).into_iter().filter(|f| f.contains("-say-______")).collect();
    let has = |end: &str, want: &[u8]| zh.iter().filter(|f| f.ends_with(end) && std::fs::read(sd.join(f)).is_ok_and(|b| b.ends_with(want))).count();
    t.check(
        "--shot: two pictures whose names are the same once kept (Chinese): both kept, the second's name -2, from another machine and here",
        z1.rc == 0 && z2.rc == 0 && zh.len() == 4 && has("-say-______.png", b"zh-one") == 2 && has("-say-______-2.png", b"zh-two") == 2,
        &[&z1, &z2, &zh.join(" ")],
    );
    t.check("#1097 far cards: pending add --shot: the picture kept on the cards' machine byte for byte, named on the question; a non-image refused here", q1.rc == 0 && qn.ends_with("-ask-a_b.png") && qs && q2.rc != 0 && q2.has("--shot 不是圖檔") && qo, &[&q1, &q2, &qp]);
    let f1 = shn(&b.get());
    let want = format!("  這張卡還沒人接：記成 dev5 接（做它的行動）\n任務 #1 的行動 #2 做完了：二\n記在任務 #1 了\nkit: --shot 不是圖檔（內容不是 png、jpg、webp、gif）：{}/img/d.png\nrc=1\nT-2-a_b.png\nT-say-c.GIF\na same there\nc same there\nshot back here\n1\nnothing here", ss.display());
    t.check("#234 far cards (tasks=): the image goes on hc exec -i (KIT_SHOT_IN=1) with its name, kept on the cards machine byte for byte; a non-image refused here; task shot comes back", same(&f1, &want), &[&f1, &want]);

    // #79 far cards: a proof with nothing to check here goes with KIT_PROOF_WEAK=1; the cards' machine looks at the card's attachments
    fresh(&sc);
    fresh(&sw);
    t.w(&fs.join("log"), "");
    sub(t, &x, &sc, &sw, false);
    t.kit(&["task", "new", "遠端證據"]);
    t.kit(&["task", "act", "1", "一", "--agent", "far1/t5"]);
    t.kit(&["task", "act", "1", "二", "--agent", "far1/t5"]);
    t.w(&ss.join("design-79.html"), "x");
    t.kit(&["task", "say", "1", "設計稿", "--page", &ss.join("design-79.html").display().to_string()]);
    t.env("AGENTKIT_CONFIG", ss.join("far"));
    t.env("HC_TERMINAL_ID", "t5");
    t.env("FARK", t.kit_rs());
    t.path_first(&[&fs]);
    let w1 = t.kit(&["task", "act", "1", "1", "done", "--proof", "照 design-79 改好"]);
    let w2 = t.kit(&["task", "act", "1", "2", "done", "--proof", "測過"]);
    t.unenv("HC_TERMINAL_ID");
    t.unenv("FARK");
    back(t, &x);
    let lg = rd(&fs.join("log"));
    let nw = lg.lines().filter(|l| l.contains(" --env KIT_PROOF_WEAK=1 ")).count();
    let pw = rd(&sc.join("notes/tasks/proof-warn.tsv"));
    t.check(
        "#79 far cards: a proof with nothing to check on its machine: KIT_PROOF_WEAK=1 on hc exec; the cards' machine: the card's --page named: nothing said; else refused (back on stderr, exit 1), counted there",
        w1.rc == 0 && !w1.has("提醒") && w2.rc != 0 && w2.has("只寫一句話不算驗證") && !w2.has("提醒") && nw == 2 && pw.lines().count() == 1 && pw.contains("\tfar1/t5\t"),
        &[&w1, &w2, &lg, &pw],
    );

    // #371 the design pinned on a card: a --page kept on the cards' machine (<N>.pages/<name>), the same name its new version, over
    // 2 MB only its path (said); kit task design; show --json's and status --json's design; far cards: its bytes go along; the
    // patrol asks a card many work on with no page for one, once a day
    fresh(&sc);
    fresh(&sw);
    t.w(&fs.join("log"), "");
    sub(t, &x, &sc, &sw, true);
    t.w(&sc.join("tabs/t4/tab.tsv"), "agent\tdev\n");
    t.env("KIT_TAB", "t4");
    let pg = ss.join("pg371");
    let arch = pg.join("arch.html");
    let ps = |p: &Path| p.display().to_string();
    t.w(&arch, "<html><head><title> 架構 v1 </title></head></html>\n");
    t.kit(&["task", "new", "大架構"]);
    let a1 = t.kit(&["task", "say", "1", "設計稿", "--page", &ps(&arch)]);
    t.w(&arch, "<title>架構\n v2</title>\n");
    let a2 = t.kit(&["task", "say", "1", "第二版", "--page", &ps(&arch)]);
    let kept = sc.join("notes/tasks/1.pages/arch.html");
    let j = jp(&t.kit_out(&["task", "show", "1", "--json"]));
    let sj = jp(&t.kit_out(&["status", "--json"]));
    let dz = t.kit_out(&["task", "design", "1"]);
    let dp = t.kit_out(&["task", "design", "1", "--path"]);
    let dc = t.kit_out(&["task", "design", "1", "--cat"]);
    let d = j.at("design");
    t.check(
        "#371 --page: kept on the cards' machine as <N>.pages/<name>, the same name its new version; show --json and status --json: design (its <title>, the copy's path); kit task design: 設計稿：<title> and the path, --path, --cat",
        a1.rc == 0
            && a2.rc == 0
            && t.read(&kept) == "<title>架構\n v2</title>\n"
            && d.at("title").is_s("架構 v2")
            && d.at("path").is_s(&ps(&kept))
            && d.at("url").null()
            && d.at("machine").null()
            && d.at("at").n() > 1e12
            && j.at("pages").arr().len() == 1
            && sj.at("tasks").find("id", 1.0).at("design.title").is_s("架構 v2")
            && dz.text() == format!("設計稿：架構 v2\n{}", ps(&kept))
            && dp.text() == ps(&kept)
            && dc.text() == "<title>架構\n v2</title>",
        &[&a1, &a2, &dz, &dp, &dc],
    );
    let mut bg = b"<title>big</title>".to_vec();
    bg.resize(2097153, b' ');
    t.w(&pg.join("big.html"), bg);
    let a3 = t.kit(&["task", "say", "1", "大的", "--page", &ps(&pg.join("big.html"))]);
    let d3 = t.kit_out(&["task", "design", "1", "--path"]);
    let c3 = t.kit(&["task", "design", "1", "--cat"]);
    t.kit(&["task", "new", "沒附的"]);
    let n2 = t.kit(&["task", "design", "2"]);
    t.check(
        "#371 --page over 2 MB: not kept, said, its path the design's (--cat: the file itself, it is on the cards' machine); a card with no page: not_found",
        a3.rc == 0
            && a3.has("--page 超過 2 MB，沒在卡上存一份，只記路徑")
            && !sc.join("notes/tasks/1.pages/big.html").exists()
            && d3.text() == ps(&pg.join("big.html"))
            && c3.rc == 0
            && c3.text().starts_with("<title>big</title>")
            && n2.rc == 1
            && n2.has("任務 #2 還沒有設計稿"),
        &[&a3, &d3, &c3, &n2],
    );
    t.w(&pg.join("creds.env"), "TOKEN=x\n");
    let a4 = t.kit(&["task", "say", "1", "附錯", "--page", &ps(&pg.join("creds.env"))]);
    t.check(
        "#371 --page of a kind that is no page (an .env): not kept on the card, said, only its path",
        a4.rc == 0 && a4.has("--page 只在卡上存 html、md、txt、pdf、svg 和圖，這個只記路徑") && !sc.join("notes/tasks/1.pages/creds.env").exists(),
        &[&a4],
    );
    // the patrol: card 2 taken by t4, 8 actions, no page: t4 asked once a day; card 1 (pages on it) not
    t.kit(&["task", "take", "2"]);
    for i in 0..8 {
        t.kit(&["task", "act", "2", &format!("做第 {i} 件")]);
    }
    x.log_clear();
    t.kit(&["office", "patrol"]);
    t.kit(&["office", "patrol"]);
    let asked = |t: &Ctx| t.hc_log().into_iter().filter(|l| l.starts_with("send ") && l.contains("沒有附設計稿")).collect::<Vec<_>>();
    let p1 = asked(t);
    t.env("KIT_RS_NOW", (now() + 86400).to_string());
    t.kit(&["office", "patrol"]);
    t.unenv("KIT_RS_NOW");
    let p2 = asked(t);
    t.check(
        "#371 patrol: a card with 8 actions and no page: its taker asked to pin a design once a day (not again the same day; again the next); a card with a page: not",
        p1.len() == 1 && p1[0].contains(" t4 ") && p1[0].contains("#2") && !p1[0].contains("#1") && p2.len() == 2,
        &[&p1.join("\n"), &p2.join("\n")],
    );
    // (#150 action 86) a card CI opened (set event) with 8 actions, and one 4 cells took but only t4 was given its action: not asked
    let n3 = t.kit(&["task", "new", "CI 紅：abc"]);
    let f3 = sc.join("notes/tasks/3.tsv");
    t.w(&f3, &format!("{}{}\tset\t\thome/jay\tci:abc\tevent\n", t.read(&f3), now()));
    t.kit(&["task", "take", "3"]);
    for i in 0..8 {
        t.kit(&["task", "act", "3", &format!("修第 {i} 件")]);
    }
    let n4 = t.kit(&["task", "new", "四格接的"]);
    for c in ["t5", "t6", "t7", "t4"] {
        t.env("KIT_TAB", c);
        t.kit(&["task", "take", "4"]);
    }
    t.kit(&["task", "act", "4", "做一件"]);
    x.log_clear();
    t.env("KIT_RS_NOW", (now() + 2 * 86400).to_string());
    t.kit(&["office", "patrol"]);
    t.unenv("KIT_RS_NOW");
    let p3 = asked(t);
    t.check(
        "#150 action 86 patrol: a card an event opened, and takers with no action, don't need a design; the 8-action card still asked",
        n3.has("#3") && n4.has("#4") && p3.len() == 1 && p3[0].contains("#2") && !p3[0].contains("#3") && !p3[0].contains("#4"),
        &[&n3, &n4, &p3.join("\n")],
    );
    // far cards: the page's bytes on hc exec -i, kept on the cards' machine; kit task design from there
    t.unenv("KIT_TAB");
    let fp = ss.join("farpg/草稿 1.html");
    t.w(&fp, "<title>遠端稿</title>\n");
    t.w(&fs.join("log"), "");
    t.env("AGENTKIT_CONFIG", ss.join("far"));
    t.env("HC_TERMINAL_ID", "t5");
    t.env("FARK", t.kit_rs());
    t.path_first(&[&fs]);
    let f1 = t.kit(&["task", "say", "1", "遠端稿", "--page", &ps(&fp)]);
    let fz = t.kit_out(&["task", "design", "1"]);
    let fc = t.kit_out(&["task", "design", "1", "--cat"]);
    // (#829) a page read from there keeps its own end: no new line, or two
    let ends = ["沒換行", "兩個換行\n\n"].map(|w| {
        let f = ss.join("farpg/尾.md");
        t.w(&f, w);
        t.kit(&["task", "say", "1", "尾", "--page", &ps(&f)]);
        t.kit2(&["task", "design", "1", "--cat", "--page", "尾.md"]).out == w
    });
    t.unenv("HC_TERMINAL_ID");
    t.unenv("FARK");
    back(t, &x);
    let fk = sc.join("notes/tasks/1.pages/草稿 1.html");
    let lg = rd(&fs.join("log"));
    t.env("AGENTKIT_CONFIG", &sc);
    let fj = jp(&t.kit_out(&["task", "show", "1", "--json"]));
    t.env("AGENTKIT_CONFIG", &x.conf);
    t.check(
        "#371 far cards: --page's bytes go on hc exec -i (KIT_SHOT_IN=1), kept on the cards' machine; its line keeps <machine>:<path>; kit task design there, a page's last line end as it is (#829)",
        f1.rc == 0
            && ends == [true, true]
            && t.read(&fk) == "<title>遠端稿</title>\n"
            && lg.lines().any(|l| l.starts_with("exec --on store --timeout 60 -i --env KIT_TASKS_HERE=1 --env KIT_SHOT_IN=1 ") && l.contains(" -- kit task say 1 遠端稿 --page far1:"))
            && fz.text() == format!("設計稿：遠端稿\n{}", ps(&fk))
            && fc.text() == "<title>遠端稿</title>"
            && fj.at("pages").arr().iter().any(|p| p.at("machine").is_s("far1") && p.at("path").is_s(&ps(&fp))),
        &[&f1, &fz, &fc, &format!("{ends:?}"), &lg],
    );

    // #261 --wait ci:<sha> on a rerun, ci:<sha>@next
    fresh(&sc);
    fresh(&sw);
    sub(t, &x, &sc, &sw, false);
    let mut b = Buf::default();
    t.kit(&["task", "new", "重跑"]);
    t.kit(&["event", "ci", "abc1234", "fail"]);
    t.kit(&["event", "ci", "abc1234", "queued"]);
    t.kit(&["event", "ci", "def5678", "fail"]);
    b.o(&t.kit(&["task", "act", "1", "等重跑", "--wait", "ci:abc1234"]));
    b.o(&t.kit(&["task", "act", "1", "等下一次", "--wait", "ci:def5678@next"]));
    b.o(&t.kit(&["task", "act", "1", "等舊的", "--wait", "ci:def5678"]));
    let o = t.kit(&["task", "act", "1", "壞的", "--wait", "pr:3@next"]);
    b.o(&o);
    b.s(&format!("rc={}", o.rc));
    let met = |p: &Path| rd(p).lines().map(|l| cut(l, &[2, 5, 6])).filter(|l| l.starts_with("met")).collect::<Vec<_>>();
    let c1 = sc.join("notes/tasks/1.tsv");
    for l in met(&c1) {
        b.s(&format!("before: {l}"));
    }
    t.kit(&["event", "ci", "abc1234", "ok"]);
    t.kit(&["event", "ci", "def5678", "ok"]);
    for l in met(&c1) {
        b.s(&l);
    }
    back(t, &x);
    let r1 = shn(&b.get());
    let want = "任務 #1 記下行動 #1：等重跑（等 ci:abc1234，預計 40 分鐘內）
任務 #1 記下行動 #2：等下一次（等 ci:def5678，預計 40 分鐘內，等下一次結果（之前的不算））
任務 #1 記下行動 #3：等舊的（等 ci:def5678；已經紅了（HH:MM），不用等，現在就做（重跑同一個 sha：--wait ci:def5678@next 等下一次結果））
kit: 不對的鍵：pr:3@next（ci、scratch：7 到 40 位的 sha；review：完整的 sha，commit 40 位或檔案的整串 sha256 64 位（kit event 還收舊的短等待用的前綴）；ci 還沒推：next@<repo>（英文字母、數字、. _ -）；ci 等 GitHub PR 的 checks：pr/<owner>/<repo>/<號碼>@<sha>（這個資料夾的 repo 可寫 pr/<號碼>@<sha>）；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；act：<卡>#<行動>（同一張卡 #<行動>）；time：HH:MM、+20m、+3h（從現在起）、明天 HH:MM、12/10 HH:MM、2026-12-10 HH:MM（只寫日期是那天 HH:MM）或 Unix 秒）
rc=1
before: met\t設等待前就到了：ci def5678 紅（HH:MM）\t3|fail
met\t設等待前就到了：ci def5678 紅（HH:MM）\t3|fail
met\t\t1|ok
met\t\t2|ok";
    t.check("#261 --wait ci:<sha>: its result, then queued again (a rerun): waits for the rerun; ci:<sha>@next: the old red not counted, met by the next result; a red without @next: met, says @next; @next only on ci, scratch", same(&r1, want), &[&r1]);

    // (#585, t10v) --after and --wait on one action: woken when both are there, whichever comes last
    fresh(&sc);
    fresh(&sw);
    sub(t, &x, &sc, &sw, false);
    t.kit(&["task", "new", "兩個都要"]);
    t.kit(&["task", "act", "1", "前置一"]);
    let w2 = t.kit(&["task", "act", "1", "等 CI 也等前置一", "--wait", "ci:abc1234", "--after", "1"]);
    t.kit(&["task", "act", "1", "前置二"]);
    t.kit(&["task", "act", "1", "等前置二也等 CI", "--wait", "ci:def5678", "--after", "3"]);
    let (e1, d1) = (t.kit(&["event", "ci", "abc1234", "fail"]), t.kit(&["task", "act", "1", "1", "done", "--proof", "#7 過"]));
    let (d3, e3) = (t.kit(&["task", "act", "1", "3", "done", "--proof", "#7 過"]), t.kit(&["event", "ci", "def5678", "ok"]));
    let c1 = rd(&sc.join("notes").join("tasks").join("1.tsv"));
    back(t, &x);
    t.check(
        "#585: --wait come before its --after is done: kept (met), no one woken; the after done then wakes it, saying what came first (a red: 沒過). The after done first: not woken; the event then wakes it",
        e1.has("行動 #2") && e1.has("還要等 --after") && !e1.has("沒有行動在等") && c1.contains("\t2|fail") && d1.has("輪到行動 #2") && d1.has("先到的 ci abc1234 沒過") && !d3.has("輪到行動 #4") && e3.has("行動 #4"),
        &[&w2, &e1, &d1, &d3, &e3],
    );
}
