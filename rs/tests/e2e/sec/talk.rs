//! (#1278) kit talk: what the assistant in Herdr's panel is shown of the screen (see), the draft its owner pressed for made one
//! task (open). What must not go: a root cell, a private card, what looks like a secret; who must not press: a cell, a machine.
use crate::ctx::{Ctx, Out};
use std::io::Write as _;
use std::process::Stdio;

fn talk(t: &mut Ctx, a: &[&str], stdin: &str) -> Out {
    let v: Vec<&str> = std::iter::once("talk").chain(a.iter().copied()).collect();
    t.kit_in(stdin, &v)
}
/// kit ARGS from tab t7
fn t7(t: &mut Ctx, a: &[&str]) -> Out {
    t.env("KIT_TAB", "t7");
    let o = t.kit(a);
    t.unenv("KIT_TAB");
    o
}

pub fn run(t: &mut Ctx) {
    t.task_setup();
    let (d, c) = (t.task_dir(), t.task_dir().join("conf"));
    let src = d.join("src");
    t.w(&c.join("machine.yaml"), format!("name: here\nsources:\n  - {}\n", src.to_string_lossy().replace('\\', "/")));
    t.w(&src.join("kit.yaml"), "name: src\n");
    t.w(&src.join("agents/dev.md"), "---\nname: dev\ntitle: 報表工程\nchannels: [reports]\n---\nx\n");
    t.w(&src.join("agents/qa.md"), "---\nname: qa\ntitle: 測試\nchannels: [quality]\n---\nx\n");
    t.w(&src.join("agents/tutor.md"), "---\nname: tutor\ntitle: 老師\ntools:\n  only: [mcp__jobs__next]\n---\nx\n");
    t.w(&c.join("tabs/t9/tab.tsv"), "agent\ttutor\n");
    t.w(&c.join("office.conf"), "machine=here\nboss=dev\n");
    // t7 dev, t8 qa, t9 one with no way to a card, t10 a window onto a root cell, t11 a shell left where an agent was
    let one = |a: &str, g: &str| format!("{{\"address\":\"{a}\",\"agent\":\"{g}\",\"state\":\"live\"}}");
    let ls = [one("t7", "claude-code"), one("t8", "claude-code"), one("t9", "claude-code"), one("t10", "claude-code"), one("t11", "zsh"), one("t12", "claude-code"), one("root/t1", "claude-code")];
    t.w(&d.join("fakehc/ls.json"), format!("{{\"machines\":[],\"terminals\":[{}]}}", ls.join(",")));
    let get = |t: &mut Ctx, a: &str, l: &str| {
        t.w(&d.join(format!("fakehc/get/{a}.json")), format!("{{\"address\":\"{a}\",\"foreground\":{{\"argv\":[\"claude\"],\"name\":\"claude\",\"pid\":null}},\"labels\":{{{l},\"where\":\"電腦 / 報表 token=abc123\"}}}}\n"));
    };
    get(t, "t7", "\"kit.role\":\"dev\"");
    get(t, "t8", "\"kit.role\":\"qa\"");
    get(t, "t9", "\"kit.role\":\"tutor\"");
    get(t, "t10", "\"kit.role\":\"dev\",\"kit.root\":\"root/t1\"");
    get(t, "t11", "\"kit.role\":\"dev\"");
    // t12 one with root's role, read as any other; root/t1 as if hc here could read it and nothing said it is root's
    get(t, "t12", "\"kit.role\":\"server-root\"");
    t.w(&d.join("fakehc/get/root_t1.json"), "{\"address\":\"root/t1\",\"labels\":{\"kit.role\":\"dev\"}}\n");
    t.hc_on();

    t7(t, &["task", "new", "報表欄位被切掉", "--goal", "報表的欄位不會被切掉", "--bounds", "只改畫面，不動資料", "--verify", "窄視窗截圖看得到全部欄位"]);
    t7(t, &["task", "say", "1", "巡邏：很久沒動了"]);
    t7(t, &["task", "say", "1", "測試機在 192.168.1.20，password=hunter2 就能進"]);
    t7(t, &["task", "new", "不給別人看的事", "--private"]);

    let to = "\"to\": [{\"at\": \"here/t7\", \"name\": \"報表工程\"}, {\"at\": \"here/t8\", \"name\": \"測試\"}]}";
    let s1 = talk(t, &["see", "--task", "1", "--cell", "t7", "--selection"], "連 10.0.0.5\n這段");
    t.check(
        "talk see: the card (what looks like a secret out, the patrol's words left out), the cell by its role and tab, the words he picked, whom a task can go to: no root cell, no window onto one, none that cannot read a card, no shell",
        s1.rc == 0
            && s1.has("{\"card\": {\"no\": 1, \"title\": \"報表欄位被切掉\", \"goal\": \"報表的欄位不會被切掉\", \"bounds\": \"只改畫面，不動資料\", \"check\": \"窄視窗截圖看得到全部欄位\", \"state\": \"還沒人接\", \"recent\": [\"報表工程：測試機在 〔遮掉〕，password=〔遮掉〕 就能進\"]}, ")
            && s1.has("\"cell\": {\"at\": \"here/t7\", \"role\": \"報表工程\", \"title\": \"報表 token=〔遮掉〕\", \"note\": \"\"}, \"selection\": \"連 〔遮掉〕 這段\", ")
            && s1.has(to),
        &[&s1],
    );
    let root = ["root/t1", "t10", "t77", "t12"].map(|x| talk(t, &["see", "--task", "1", "--cell", x, "--selection"], "這段"));
    t.check("talk see in front of a root cell, a window onto one, one with root's role, or one hc cannot read: whom a task can go to and nothing else", root.iter().all(|o| o.rc == 0 && o.text().contains(&format!("{{{to}")) && !o.has("報表欄位") && !o.has("這段")), &[&root[0], &root[1], &root[2], &root[3]]);
    let pv = talk(t, &["see", "--task", "2"], "");
    let none = talk(t, &["see", "--task", "9"], "");
    let bare = talk(t, &["see"], "");
    let bad = talk(t, &["see", "--task", "../1"], "");
    t.check("talk see: a private card, one that is not there: not given; no words: only whom; not a number: refused", [&pv, &none, &bare].iter().all(|o| o.rc == 0 && o.text().contains(&format!("{{{to}")) && !o.has("不給別人看")) && bad.rc == 1, &[&pv, &none, &bare, &bad]);

    // ---------- open ----------
    let draft = |id: &str, ti: &str, bounds: &str, to: &str| format!("{{\"id\":\"{id}\",\"rev\":3,\"title\":\"{ti}\",\"goal\":\"報表可以匯出成檔案\",\"bounds\":\"{bounds}\",\"check\":\"按匯出，檔案打得開\",\"to\":\"{to}\",\"from\":\"小幫手\"}}\n");
    let b = "只做這一頁，別的頁不動";
    let cards = |t: &Ctx| std::fs::read_dir(t.task_dir().join("conf/notes/tasks")).map(|r| r.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tsv") && e.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit())).count()).unwrap_or(0);
    let o0 = {
        t.env("KIT_TAB", "t7");
        let o = talk(t, &["open"], &draft("d1", "匯出報表", b, ""));
        t.unenv("KIT_TAB");
        o
    };
    t.env("HC_PEER", "far");
    let o1 = talk(t, &["open"], &draft("d1", "匯出報表", b, ""));
    t.unenv("HC_PEER");
    let o2: Vec<Out> = [draft("d1", "匯出報表", "", "here/t8"), draft("d1", "匯出報表", "之後再補", "here/t8"), draft("d1", "匯出報表", b, "root/t1"), draft("d1", "匯出報表", b, "here/t10"), draft("d1;x", "匯出報表", b, ""), "{\"id\":\"d1\",\"x\":{\"title\":1}}".into(), "[]".into(), draft("d1", "匯出\u{202e}報表", b, ""), draft("d1", "匯出報表", b, "").replace("{\"id\"", "{\"level\":\"緊急\",\"id\""), draft("d1", "匯出報表", b, "here/t12")].iter().map(|x| talk(t, &["open"], x)).collect();
    t.check(
        "talk open from a cell, from another machine, without one of the three or with one that puts it off, to a root cell or none on the list, an id or JSON that is none, a character that turns the line around, a field there is none of: exit 1, why on stderr, nothing opened",
        [&o0, &o1].into_iter().chain(&o2).all(|o| o.rc == 1 && o.has("kit: ")) && o0.has("只有站長在畫面上按") && o1.has("這台不做「kit talk open」") && o2[7].has("草稿看不懂") && o2[8].has("草稿看不懂") && o2[9].has("現在派不到") && o2[0].has("邊界條件還沒寫") && o2[1].has("邊界條件") && o2[2].has("現在派不到 root/t1") && o2[3].has("現在派不到") && cards(t) == 2,
        &[&o0, &o1, &o2[0], &o2[1], &o2[2], &o2[3], &o2[4], &o2[5], &o2[6], &o2[7], &o2[8], &o2[9]],
    );
    // the same two words of kit task new, as anyone may type them: they say the owner pressed
    let own = ["task", "new", "沒有人按過的事", "--goal", "報表可以匯出成檔案", "--bounds", b, "--verify", "按匯出，檔案打得開"];
    let with = |x: &[&'static str]| own.iter().copied().chain(x.iter().copied()).collect::<Vec<_>>();
    let n1 = t7(t, &with(&["--via", "小幫手"]));
    let n2 = t7(t, &with(&["--once", "talk-d1"]));
    t.env("HC_PEER", "far");
    t.env("KIT_TAB", "far/t3");
    let n3 = t.kit(&with(&["--via", "小幫手", "--by-owner"]));
    t.unenv("HC_PEER");
    t.unenv("KIT_TAB");
    t.check(
        "task new --via, --once from a cell here or another machine's: refused, nothing opened",
        [&n1, &n2, &n3].iter().all(|o| o.rc == 1 && o.has("只有站長在畫面上按「要做」時才用")) && cards(t) == 2,
        &[&n1, &n2, &n3],
    );
    let p1 = talk(t, &["open"], &draft("d1", "--to root 匯出\u{200b}報表", b, "here/t8"));
    let p2 = talk(t, &["open"], &draft("d1", "--to root 匯出報表", b, "here/t8"));
    let show = t.kit(&["task", "show", "3"]);
    let js = t.kit(&["task", "show", "3", "--json"]);
    t.check(
        "talk open: the draft a task, given to its cell in that role's channel, saying who wrote it and what the press is not; a title that looks like a flag is a title; pressed again: the same task, no second one",
        p1.rc == 0 && p1.text().trim() == "{\"task\": 3, \"host\": \"here\"}" && p2.rc == 0 && p2.text() == p1.text() && cards(t) == 3 && show.has("--to root 匯出報表") && show.has("目標：報表可以匯出成檔案") && show.has("小幫手 整理，站長在畫面上按了「要做」。這不算站長的原話") && js.has("\"channel\": \"quality\"") && js.has("\"tabs\": [\"t8\"]") && t.hc_log().iter().any(|l| l.starts_with("send ") && l.contains("t8")),
        &[&p1, &p2, &show, &js],
    );
    let p3 = talk(t, &["open"], &draft("d1", "--to root 匯出報表", "這一頁和手機那頁都做", "here/t8"));
    let p5 = talk(t, &["open"], &draft("d1", "--to root 匯出報表", b, "here/t7"));
    t.check("talk open: the same draft with other words or for another cell after it was opened: exit 1, which task it is", [&p3, &p5].iter().all(|o| o.rc == 1 && o.has("已經開成任務 #3 了")) && cards(t) == 3, &[&p3, &p5]);
    let p4 = talk(t, &["open"], &draft("d2", "找不到人做的事", b, ""));
    let s4 = t.kit(&["task", "show", "4", "--json"]);
    t.check("talk open, given to nobody: the supervisor's, in its channel", p4.rc == 0 && s4.has("\"channel\": \"reports\"") && s4.has("t7"), &[&p4, &s4]);

    // two presses at once (the computer's and the phone's)
    let x = draft("d3", "同時按兩次的事", b, "here/t8");
    let two: Vec<_> = (0..2)
        .map(|_| {
            let mut c = t.cmd(t.kit_exe());
            let mut k = c.args(["talk", "open"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("kit");
            k.stdin.take().expect("stdin").write_all(x.as_bytes()).expect("written");
            k
        })
        .collect();
    let two: Vec<String> = two.into_iter().map(|k| String::from_utf8_lossy(&k.wait_with_output().expect("kit").stdout).into_owned()).collect();
    t.check("talk open twice at the same time: one task, both told it", two.iter().all(|o| o.trim() == "{\"task\": 5, \"host\": \"here\"}") && cards(t) == 5, &[&two[0], &two[1]]);

    // another computer of the owner's, its cards kept here: no tab found there, its user's name in its place; with desk= too
    t.env("HC_PEER", "laptop");
    t.env("KIT_TAB", "laptop/bob");
    let f1 = t.kit(&with(&["--once", "talk-d5", "--via", "小幫手", "--to", "t8"]));
    let conf = t.read(&c.join("office.conf"));
    t.w(&c.join("office.conf"), format!("{conf}desk=laptop\n"));
    t.env("KIT_DESK", "1");
    let f2 = t.kit(&with(&["--once", "talk-d6", "--via", "小幫手", "--to", "t8"]));
    for v in ["HC_PEER", "KIT_TAB", "KIT_DESK"] {
        t.unenv(v);
    }
    t.check("task new --once --via from the owner's other computer, in no cell there (desk= listing it or not): opened", f1.rc == 0 && f2.rc == 0 && cards(t) == 7, &[&f1, &f2]);

    // the cards on another machine whose answer is not one: not known whether it was opened
    t.w(&c.join("office.conf"), "machine=here\ntasks=there\n");
    let u = talk(t, &["open"], &draft("d4", "回的看不懂的事", b, "here/t8"));
    t.check("talk open, the cards' machine's answer not understood: exit 2, may be asked again", u.rc == 2 && u.has("不知道有沒有開成"), &[&u]);
}
