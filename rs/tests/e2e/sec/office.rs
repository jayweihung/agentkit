//! kit office (say, patrol, mine, report, metrics), kit channel, and the office's lines in status and stopcheck
//! (tests/sh/office.sh on Linux and macOS, tests/ps/office.ps1 on Windows). The two old sections build different cards in a
//! different order (numbers, fixtures), so each OS has its own run here, its steps named and checked as its old section did;
//! sh's kit.ps1 comparisons (if [ -n "$PWSH" ]) are not here: kit.ps1 is gone.
use crate::ctx::{Ctx, Out, Out2};
use std::path::{Path, PathBuf};

#[allow(dead_code)]
mod jv {
    include!("../jv.rs");
}
use jv::{cut, flines, jp, kin, kin_out, J};

const S: &str = "幫我把手機 App 的登入頁改成用指紋，然後順便檢查一下設定頁在小螢幕上的排版有沒有跑掉";

pub fn run(t: &mut Ctx) {
    t.env("TASK_ACTMANY", "1000"); // (cards here gather many actions; the reminder (#90) is checked in task)
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

// ---------- what both runs lean on ----------

/// where kit runs: its folder and AGENTKIT_CONFIG
#[derive(Clone, Copy)]
struct At<'a> {
    cwd: &'a Path,
    conf: &'a Path,
}
/// kit A in AT; HC (a folder with a fake hc) first on PATH; OUT: its stdout alone (2>/dev/null), else 2>&1
fn k(t: &mut Ctx, at: At, hc: Option<&Path>, out: bool, a: &[&str]) -> Out {
    t.env("AGENTKIT_CONFIG", at.conf);
    hcp(t, hc);
    let o = if out { kin_out(t, at.cwd, a) } else { kin(t, at.cwd, a) };
    hcp(t, None);
    o
}
fn ok(t: &mut Ctx, at: At, a: &[&str]) -> Out {
    k(t, at, None, false, a)
}
fn oj(t: &mut Ctx, at: At, a: &[&str]) -> Out {
    k(t, at, None, true, a)
}
fn okh(t: &mut Ctx, at: At, hc: &Path, a: &[&str]) -> Out {
    k(t, at, Some(hc), false, a)
}
fn ojh(t: &mut Ctx, at: At, hc: &Path, a: &[&str]) -> Out {
    k(t, at, Some(hc), true, a)
}
/// PATH: folder D first (PATH="$D:$PATH"), then what Ctx::new gives (bin, the fakes: an hc that knows no terminal, the runner's PATH)
fn hcp(t: &mut Ctx, d: Option<&Path>) {
    let rp = std::env::var_os("PATH").unwrap_or_default();
    let p = d.map(Path::to_path_buf).into_iter().chain([t.bin(), t.fakes()]).chain(std::env::split_paths(&rp));
    t.env("PATH", std::env::join_paths(p).unwrap_or_default());
}
/// kit A in AT, its stdout and its stderr apart (out=$(kit … 2>"$err"))
fn k2(t: &mut Ctx, at: At, hc: Option<&Path>, a: &[&str]) -> Out2 {
    t.env("AGENTKIT_CONFIG", at.conf);
    hcp(t, hc);
    t.cd(at.cwd);
    let o = t.kit2(a);
    hcp(t, None);
    o
}
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
fn mkd(p: &Path) {
    let _ = std::fs::create_dir_all(p);
}
/// P's text with S added
fn app(t: &Ctx, p: &Path, s: &str) {
    t.w(p, t.read(p) + s);
}
/// P's tab lines changed by F (awk -F'\t' 'BEGIN { OFS = "\t" } …'), a new line after each
fn remap(t: &Ctx, p: &Path, f: impl Fn(&mut Vec<String>)) {
    let mut o = String::new();
    for l in flines(p) {
        let mut c: Vec<String> = l.split('\t').map(String::from).collect();
        f(&mut c);
        o += &c.join("\t");
        o.push('\n');
    }
    t.w(p, o);
}
/// field K (1-based) of line I (0-based; past the end: the last lines counted back) of file P's lines, "" when none
fn fld(l: &[String], i: isize, k: usize) -> String {
    let i = if i < 0 { l.len() as isize + i } else { i };
    if i < 0 {
        return String::new();
    }
    l.get(i as usize).map(|x| cut(x, &[k])).unwrap_or_default()
}
fn last(p: &Path) -> String {
    flines(p).pop().unwrap_or_default()
}
/// grep -c NEEDLE P
fn cnt(p: &Path, needle: &str) -> usize {
    flines(p).iter().filter(|l| l.contains(needle)).count()
}
/// the text of a file as $(cat F) has it: the new lines at the end gone
fn cat(t: &Ctx, p: &Path) -> String {
    t.read(p).trim_end_matches('\n').to_string()
}
/// the numbers N of the N.tsv in D (ls | grep '^[0-9]*\.tsv$')
fn tsvs(d: &Path) -> Vec<u64> {
    let l = std::fs::read_dir(d).into_iter().flatten().flatten();
    l.filter_map(|e| e.file_name().to_str()?.strip_suffix(".tsv").filter(|n| n.bytes().all(|c| c.is_ascii_digit())).map(|n| n.parse().unwrap_or(0))).collect()
}
/// S matches PAT (grep -E with only [0-9]+ in it, written {n}; the rest as it is): the whole of S (WHOLE, -x) or a part
fn rx(pat: &str, s: &str, whole: bool) -> bool {
    let p: Vec<&str> = pat.split("{n}").collect();
    let at = |mut i: usize| -> bool {
        if !s[i..].starts_with(p[0]) {
            return false;
        }
        i += p[0].len();
        for q in &p[1..] {
            let d = s[i..].bytes().take_while(u8::is_ascii_digit).count();
            if d == 0 || !s[i + d..].starts_with(q) {
                return false;
            }
            i += d + q.len();
        }
        !whole || i == s.len()
    };
    if whole {
        at(0)
    } else {
        s.char_indices().map(|(i, _)| i).any(at)
    }
}
/// a line of TEXT is PAT (grep -qxE)
fn rxl(text: &str, pat: &str) -> bool {
    text.lines().any(|l| rx(pat, l, true))
}
/// JSON text with each (from, to) replaced first
fn jr(s: &str, reps: &[(&str, &str)]) -> J {
    jp(&reps.iter().fold(s.to_string(), |a, (f, to)| a.replace(f, to)))
}
/// the elements of the array X that F takes
fn sel(x: &J, f: impl Fn(&J) -> bool) -> J {
    if !matches!(x, J::Arr(_)) {
        return J::Bad;
    }
    J::Arr(x.arr().iter().filter(|e| f(e)).cloned().collect())
}
/// each element of the array X as the array of its KEYS' values ([(x["a"], x["b"]) for x in X])
fn picks(x: &J, keys: &[&str]) -> J {
    if !matches!(x, J::Arr(_)) {
        return J::Bad;
    }
    J::Arr(x.arr().iter().map(|e| J::Arr(keys.iter().map(|k| e[*k].clone()).collect())).collect())
}
/// the object X without key K (python's d.pop(K))
fn without(x: &J, key: &str) -> J {
    match x {
        J::Obj(m) => J::Obj(m.iter().filter(|(k, _)| k != key).cloned().collect()),
        _ => J::Bad,
    }
}
fn num(x: &J, n: i64) -> bool {
    *x == J::Num(n as f64)
}
fn chmodx(p: &Path) {
    kit_rs::os::chmod(p, 0o755);
}

// ---------- Linux, macOS (tests/sh/office.sh) ----------

// the fake hc (office.sh's FHC; FHP's put; @D@: its folder): --help says --ttl, ls / get their JSON, the rest logged ("HH:MM " out)
const FHC: &str = r#"#!/bin/sh
case "$*" in *--help) echo "--ttl"; exit 0;; esac
case $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac
case "$1 $2" in "get off/"*) exit 5;; esac
case $1 in get) cat "$(dirname "$0")/get.json" 2>/dev/null || echo "{\"pid\": 1, \"status\": \"idle\"}"; exit;; esac
case $1 in read) cat "$(dirname "$0")/screen.txt" 2>/dev/null; exit;; esac
printf "%s\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "@D@/log"
echo "{\"queued\":true}"
"#;
const FHP: &str = r#"#!/bin/sh
case "$*" in *--help) echo "--ttl"; exit 0;; esac
case $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac
case $1 in get) echo "{\"pid\": 1, \"status\": \"idle\"}"; exit;; esac
printf "%s\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "@D@/log"
case $1 in put) echo "{\"path\": \"/in/$2/$(basename "$3")\"}";; *) echo "{\"queued\":true}";; esac
"#;
// the deliver part's: t7 working, t3 idle, another tab not there
const FDC: &str = r#"#!/bin/sh
case "$*" in *--help) echo "--ttl"; exit 0;; esac
printf "%s\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "@D@/log"
case $1 in get) case $2 in t7) echo "{\"pid\": 11, \"status\": \"working\"}";; t3) echo "{\"pid\": 12, \"status\": \"idle\"}";; *) exit 1;; esac;; send) echo "{\"queued\":true}";; esac
"#;
// metrics': far (Windows, only listed commands run there: kit is denied, kit.cmd is not, #961) answers its part (two commits, the
// second a sha not there; a bad line each), gone is not reached
const FMX: &str = r#"#!/bin/sh
case "$*" in "exec --on far "*" kit "*) echo "{\"error\":{\"code\":\"denied\"}}" >&2; exit 1;; esac
case "$1 $2 $3" in "exec --on far") printf "commit\t@S1@\t1\tfar/t2\ncommit\t@SF@\t0\tfar/t2\nsend\tt2\t3\t0\t1\ncommit\tbad\t1\tx\nsend\tt;rm\t1\t0\t0\n";; "exec --on gone") exit 1;; *) printf "%s\n" "$*" >> "@D@/log";; esac
"#;
// held's: t7 done since @O@, t8 and t3 working
const FHD: &str = r#"#!/bin/sh
case "$*" in *--help) echo "--ttl"; exit 0;; "get t7 --json") echo "{\"status\":\"done\",\"status_ms\":@O@000}"; exit 0;; "get t8 --json") echo "{\"status\":\"working\",\"status_ms\":@O@000}"; exit 0;; "get t3 --json") echo "{\"status\":\"working\",\"status_ms\":@O@000}"; exit 0;; esac
printf "%s\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "@D@/log"
echo "{\"queued\":true}"
"#;
fn fake(t: &Ctx, d: &Path, body: &str) {
    mkd(d);
    t.w(&d.join("hc"), body.replace("@D@", &d.to_string_lossy()));
    chmodx(&d.join("hc"));
    t.w(&d.join("log"), "");
}

fn unix(t: &mut Ctx) {
    let tt = t.dir();
    let of = tt.join("office");
    let (w, conf, fhc) = (of.join("Office"), of.join("conf"), of.join("fakehc"));
    let td = conf.join("notes/tasks");
    let lg = fhc.join("log");
    mkd(&w);
    t.git(&w, &["init", "-q"]);
    t.w(&conf.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    t.w(&conf.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    fake(t, &fhc, FHC);
    let at = At { cwd: &w, conf: &conf };
    let att = At { cwd: &tt, conf: &conf }; // (status --json: run from T)
    let f = |n: &str| td.join(format!("{n}.tsv"));

    let o = ojh(t, at, &fhc, &["office", "say", S, "--json"]);
    let l = flines(&f("1"));
    let c: Vec<String> = l.iter().map(|x| cut(x, &[2, 3, 4, 6])).collect();
    let ti = fld(&l, 0, 5);
    t.check(
        "office say: a task (the title cut to 80 bytes, whole characters), the sentence its first reply, a notice, sent to the boss tab",
        o.rc == 0
            && jp(o.text()) == jp(r#"{"id":1,"boss":"boss","tab":"t3","sent":true,"from":null}"#)
            && c.join("\n") == "new\t\t\toffice\nreply\t\t\t\nnotice\t\t\tboss"
            && ti.len() <= 80
            && ti.len() > 76
            && S.starts_with(&ti)
            && fld(&l, 1, 5) == S
            && fld(&l, 2, 5) == "交給主管 boss（t3）"
            && !l.iter().any(|x| x.contains("\ttake\t")),
        &[&o, &l.join("\n")],
    );
    let log = cat(t, &lg);
    t.check(
        "office say: hc gets [#channel #N] 新的一句話 and the office steps, keyed by the notice line",
        rxl(&log, &format!("send --json --queue --key task:1:{{n}}:3 t3 [#office #1] 新的一句話：{S}。照辦公室流程：問清楚（kit pending add --task 1 --choice …）、寫目標和怎麼驗（kit task set 1 goal|verify …）、拆行動派工（kit task act 1 … --agent …；kit task say 1 --to …）。")) && log.lines().count() == 1,
        &[&log],
    );
    let o = k2(t, at, None, &["office", "say", "短的", "--channel", "home"]);
    t.check(
        "office say: the boss tab not reached: said, kept, exit 0",
        o.rc == 0 && o.out.trim_end_matches('\n') == "開了任務 #2：短的\n交給主管 boss（t3），沒送到" && o.err.contains("沒送到 t3") && fld(&flines(&f("2")), 0, 6) == "home",
        &[&o.out, &o.err],
    );
    t.w(&conf.join("office.conf"), "# who is the boss\nboss=lead\r\n");
    let o = ojh(t, at, &fhc, &["office", "say", "沒有主管格", "--json"]);
    let o2 = ok(t, at, &["office", "say", "沒有主管格。"]);
    t.check(
        "office say: no tab bound to office.conf's boss: a notice, not sent, exit 0",
        o.rc == 0
            && jp(o.text()) == jp(r#"{"id":3,"boss":"lead","tab":null,"sent":false,"from":null}"#)
            && cut(&last(&f("3")), &[2, 5, 6]) == "notice\t還沒有主管格（office.conf 的 boss=）\t"
            && flines(&lg).len() == 1
            && o2.text() == "開了任務 #4：沒有主管格。\n還沒有主管格（office.conf 的 boss=）",
        &[&o, &o2],
    );
    let st = oj(t, att, &["status", "--json"]);
    let sj = jp(st.text());
    let ks = sj.keys();
    t.check(
        "status --json: office after tasks: the boss, its tab (none: null)",
        ks.iter().position(|x| *x == "tasks").and_then(|i| ks.get(i + 1)) == Some(&"office") && sj["office"] == jp(r#"{"boss":"lead","tab":null}"#),
        &[&st],
    );
    let sf = oj(t, att, &["status", "--json", "--fields", "tasks,channels,pending"]);
    let fj = jp(sf.text());
    // a block not known: its stderr alone (2>&1 >/dev/null)
    t.env("AGENTKIT_CONFIG", &conf);
    let uk = t.kit_sh().to_string_lossy().into_owned();
    let e1 = jv::run_in(t, &tt, "sh", &["-c", "\"$0\" \"$@\" 2>&1 >/dev/null", &uk, "status", "--json", "--fields", "tasks,nope"]).text().to_string();
    t.check(
        "status --json --fields: only those blocks (the same as the whole), in its order; a block not known: usage",
        fj.keys() == ["kit", "api", "user", "at", "pending", "tasks", "channels"] && ["pending", "tasks", "channels"].iter().all(|x| fj[*x] == sj[*x]) && e1.contains("沒有這一塊：nope"),
        &[&sf, &e1],
    );
    t.w(&conf.join("office.conf"), "boss=Lead\n");
    let e1 = oj(t, at, &["office", "say", "x", "--json"]);
    let e2 = oj(t, at, &["office", "say", "--json"]);
    let z = "0".repeat(301);
    let e3 = oj(t, at, &["office", "say", &z, "--json"]);
    let e4 = ok(t, at, &["office", "say", "x", "--channel", "Bad.Name"]);
    let e5 = ok(t, at, &["office", "say", "x", "--bogus"]);
    let e6 = ok(t, at, &["office", "nothing"]);
    let j1 = jp(e1.text());
    t.check(
        "office say: a bad boss name, nothing to say, too long, a bad channel, a bad option: refused, no task made",
        e1.rc != 0
            && j1["error"]["code"].s() == "usage"
            && j1["error"]["message"].s().contains("office.conf")
            && e2.rc != 0
            && jp(e2.text())["error"]["code"].s() == "usage"
            && e3.rc != 0
            && jp(e3.text())["error"]["code"].s() == "too-long"
            && e4.rc != 0
            && e4.has("頻道名稱")
            && e5.rc != 0
            && e6.rc != 0
            && !f("5").exists(),
        &[&e1, &e2, &e3, &e4, &e5, &e6],
    );
    let o = oj(t, att, &["status", "--json"]);
    t.check("status --json: a bad boss name: as written, tab null", jp(o.text())["office"] == jp(r#"{"boss":"Lead","tab":null}"#), &[&o]);
    let _ = std::fs::remove_file(conf.join("office.conf"));
    let o = oj(t, att, &["status", "--json"]);
    t.check("status --json: no office.conf: boss, its bound tab", jp(o.text())["office"] == jp(r#"{"boss":"boss","tab":"t3"}"#), &[&o]);

    // patrol, on a fake clock: lines written 3 hours back
    let n0 = now();
    let (o, r) = (n0 - 10800, n0 - 300);
    let os = o.to_string();
    t.w(&f("7"), format!("{o}\tnew\t\t\t卡住的\toffice\n{o}\ttake\tdev\tt7\t\t\n{o}\tact\t\t\t一\t|\n{o}\tact\tdev\tt7\t二\t1|\n{o}\tactdone\t\t\t一\t1\n"));
    t.w(&f("8"), format!("{o}\tnew\t\t\t剛動過\toffice\n{o}\ttake\tdev\tt7\t\t\n{r}\treply\tdev\tt7\t在做\t\n"));
    t.w(&f("9"), format!("{o}\tnew\t\t\t沒人接\t\n"));
    t.w(&f("10"), format!("{o}\tnew\t\t\t做完了\t\n{o}\ttake\tdev\tt7\t\t\n{o}\tdone\t\t\t下次\t\n"));
    t.w(&f("26"), format!("{o}\tnew\t\t\t定期查\toffice\n{o}\ttake\tdev\tt7\t\t\n{o}\tevery\tdev\tt7\t查一次\t10:00|t7\n"));
    t.env("KIT_TAB", "t7");
    ok(t, at, &["pending", "add", "--keep", "--id", "q1", "--task", "7", "要你決定", "--by-hand", "要他本人"]); // (#467: a tab's with no choices only --by-hand)
    t.unenv("KIT_TAB");
    remap(t, &f("7"), |c| {
        if c.get(1).is_some_and(|x| x == "ask") {
            c[0] = os.clone();
        }
    });
    let q1 = conf.join("notes/pending/q1");
    let mut ql = flines(&q1);
    if ql.len() >= 4 {
        ql[3] = os.clone();
    }
    t.w(&q1, ql.iter().map(|x| format!("{x}\n")).collect::<String>());
    let oo = [("@O@", os.as_str())];
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check(
        "office patrol --json: taken and quiet 2h (idle), an action whose after are done 2h (act); not new, done or lively ones, nor one asked of jay 1h ago (#335: it waits on jay), nor a recurring card between runs (#492: nothing to do till its rule)",
        p.rc == 0 && jp(p.text()) == jr(r#"{"stuck":[{"id":7,"why":"idle","since":@O@000,"text":"卡住的","nudged":0,"escalated":false},{"id":7,"why":"act","since":@O@000,"text":"二","nudged":0,"escalated":false}],"unwired":[],"repeats":[],"jay_close":[{"id":7,"question":"q1","since":@O@000,"auto_at":null}]}"#, &oo),
        &[&p],
    );
    let p = ok(t, at, &["office", "patrol"]);
    t.check("office patrol: one line each", p.text() == "#7 很久沒有動靜（3 小時前起）：卡住的\n#7 等的行動都做完了還沒開始（3 小時前起）：二\n等站長答才能收的卡：\n  #7 q1「要你決定」（3 小時前起，沒有期限：要站長本人答）", &[&p]);
    app(t, &f("26"), &format!("{o}\teverystop\tdev\tt7\t不查了\t1\n"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check("office patrol: its rule stopped, a quiet recurring card is idle again", sel(&jp(p.text())["stuck"], |x: &J| num(&x["id"], 26)).to_string().contains("\"idle\""), &[&p]);
    drop(std::fs::remove_file(f("26")));
    // #895: a window's look (--json) gets the round kept under a minute, not one of its own; one kept longer too, and a new round
    // starts by itself for the next look
    t.env("KIT_PATROL_KEEP", "60");
    let (kf, nothing) = (conf.join("patrol.json"), "{\"stuck\": []}\n");
    t.w(&kf, nothing);
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check("office patrol --json: the last round's answer, kept under a minute", p.text() == nothing.trim_end() && t.read(&kf) == nothing, &[&p]);
    let _ = std::fs::File::options().write(true).open(&kf).and_then(|h| h.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(90)));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    let next = (0..300).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        cat(t, &kf).contains("\"idle\"")
    });
    t.check("office patrol --json: older than a minute: that answer at once, and a round of its own for the next one", p.text() == nothing.trim_end() && next, &[&p]);
    t.env("KIT_PATROL_KEEP", "0");
    // #286: patrol did not run for ~3 h (the Mac down): that time is not counted, nothing is stuck; the gap is kept in down.tsv
    t.w(&conf.join("patrol.beat"), format!("{}\n", o + 60));
    let p = ok(t, at, &["office", "patrol"]);
    let dw = cat(t, &conf.join("down.tsv"));
    t.check(
        "office patrol: the 3 hours patrol did not run (patrol.beat older than KIT_DOWN_GAP) are not counted: nothing stuck; down.tsv has the gap",
        p.text() == "（沒有卡住的任務）\n等站長答才能收的卡：\n  #7 q1「要你決定」（3 小時前起，沒有期限：要站長本人答）" && dw.lines().map(|x| cut(x, &[1])).collect::<Vec<_>>().join("\n") == (o + 60).to_string(),
        &[&p, &dw],
    );
    let _ = std::fs::remove_file(conf.join("down.tsv"));
    let _ = std::fs::remove_file(conf.join("patrol.beat"));
    // kit office mine: what waits on you, one list (#171): the question (--by-hand, no choices: turn), the card's stuck lines as one, a red CI
    let ev = td.join("events.tsv");
    let ev0 = t.read(&ev);
    app(t, &ev, &format!("{r}\tci\taaaa1111\tfail\t紅了\trepo1\tt9\n{r}\tci\tbbbb2222\tok\t綠\trepo2\tt9\n"));
    let m = oj(t, at, &["office", "mine", "--json"]);
    let m2 = oj(t, at, &["office", "mine"]);
    let d = jp(m.text());
    let it = &d["items"];
    t.check(
        "office mine --json: turn (a --by-hand question with no choices), ci (repo1 red), stuck (card 7, its 2 lines as one, ask left to pending); counts, channels",
        m.rc == 0
            && picks(it, &["kind", "id"]) == jr(r#"[["turn","ask:q1"],["ci","ci:aaaa1111"],["stuck","stuck:7:@O@"]]"#, &oo)
            && num(&it[0]["card"], 7)
            && it[0]["title"].s() == "卡住的"
            && it[0]["channel"].s() == "office"
            && it[0]["text"].s() == "要你決定"
            && it[0]["choices"] == jp("[]")
            && it[0]["sign"] == J::Bool(false)
            && it[1]["repo"].s() == "repo1"
            && it[1]["text"].s() == "紅了"
            && num(&it[2]["n"], 2)
            && num(&it[2]["at"], o * 1000)
            && d["counts"] == jr(r#"{"ask":{"n":0,"oldest":null},"turn":{"n":1,"overdue":0,"oldest":@O@000},"stuck":{"n":1,"oldest":@O@000,"card":7},"red":{"n":1,"step":null},"reply":{"n":0}}"#, &oo)
            && d["channels"] == jp(r#"[{"channel":"office","waits":1,"stuck":1}]"#)
            && m2.lines().next() == Some("等你答 0、要你做 1（逾期 0）、回你 0、卡住 1、CI 紅 1"),
        &[&m, &m2],
    );
    let sid = format!("stuck:7:{o}");
    let c1 = oj(t, at, &["office", "mine", "--clear", &sid, "--json"]);
    let c2 = oj(t, at, &["office", "mine", "--json"]);
    let c3 = oj(t, at, &["office", "mine", "--cleared", "--json"]);
    let e1 = ok(t, at, &["office", "mine", "--clear", "a b"]);
    let ids = |x: &J| x.arr().iter().map(|e| e["id"].s().to_string()).collect::<Vec<_>>();
    let j2 = jp(c2.text());
    t.check(
        "office mine --clear: kept, left out of the list (the rest stay); --cleared lists it; a bad id: usage",
        c1.rc == 0 && jp(c1.text()) == jr(r#"{"cleared":"stuck:7:@O@"}"#, &oo) && ids(&j2["items"]) == ["ask:q1", "ci:aaaa1111"] && num(&j2["counts"]["stuck"]["n"], 0) && ids(&jp(c3.text())["cleared"]) == [sid.as_str()] && e1.rc != 0 && e1.has("編號只能"),
        &[&c1, &c2, &c3, &e1],
    );
    app(t, &ev, &format!("{r}\tci\tdddd4444\tfail\t#9 CI 紅（dddd444）：② Unit 沒過\trepo1\tt9\n"));
    let c7 = t.read(&f("7"));
    let dl = conf.join("decisions.log");
    let d0 = t.read(&dl);
    app(t, &dl, &format!("{}\tq1\t要你決定\t好\th\tt7\tdev\t\t\tdesktop\t\n", o + 1));
    app(t, &f("7"), &format!("{r}\treply\tdev\tt7\t照你說的改好了\t\n{r}\treply\t\thome/jay\t程式的通知\t\n"));
    let m = oj(t, at, &["office", "mine", "--json"]);
    let d = jp(m.text());
    let it = sel(&d["items"], |x| matches!(x["kind"].s(), "reply" | "ci"));
    let rs = r.to_string();
    t.check(
        "office mine: a tab's reply after you answered on that card (reply; a program's line not), a red run's step from its text",
        picks(&it, &["kind", "id", "who", "text"]) == jr(r##"[["reply","reply:7:@R@","t7","照你說的改好了"],["ci","ci:dddd4444","t9","#9 CI 紅（dddd444）：② Unit 沒過"]]"##, &[("@R@", &rs)])
            && it[1]["step"].s() == "② Unit 沒過"
            && d["counts"]["red"] == jp(r#"{"n":1,"step":"② Unit 沒過"}"#)
            && d["counts"]["reply"] == jp(r#"{"n":1}"#),
        &[&m],
    );
    t.w(&f("7"), &c7);
    t.w(&dl, &d0);
    app(t, &ev, &format!("{r}\tci\tcccc3333\tok\t綠了\trepo1\tt9\n"));
    let m = oj(t, at, &["office", "mine", "--json"]);
    t.check("office mine: a repo green again: not red", num(&jp(m.text())["counts"]["red"]["n"], 0), &[&m]);
    t.w(&ev, &ev0);
    let _ = std::fs::remove_file(td.join("mine-cleared.tsv"));
    let p1 = oj(t, at, &["office", "patrol", "--idle", "600", "--json"]);
    let p2 = oj(t, at, &["office", "patrol", "--idle", "1", "--json"]);
    t.check(
        "office patrol --idle MIN: the idle window (an ask of jay: not stuck, #335)",
        picks(&jp(p1.text())["stuck"], &["why"]) == jp("[]") && picks(&jp(p2.text())["stuck"], &["id", "why"]) == jp(r#"[[8,"idle"],[7,"idle"],[7,"act"]]"#),
        &[&p1, &p2],
    );
    t.w(&lg, "");
    let p = okh(t, at, &fhc, &["office", "patrol", "--nudge", "--json"]);
    let d = jp(p.text());
    let log = cat(t, &lg);
    t.check(
        "office patrol --nudge --json: only the JSON (stderr too: what the nudges say is not printed); said to the takers through kit task say (a reply line each), [#channel #N] 巡邏：; ask (waits on jay, #335): not stuck, not said",
        d["stuck"].len() == 2
            && d["stuck"].arr().iter().all(|x| x["why"].s() != "ask")
            && log.lines().count() == 2
            && rxl(&log, "send --json --queue --key task:7:patrol --ttl {n} t7 [#office #7] 巡邏：很久沒有動靜，現在卡在哪？（行動 #2 沒在等什麼：做完、drop，或加 --wait／--after）")
            && !log.contains("問的事還沒有回")
            && log.contains(" t7 [#office #7] 巡邏：等的行動都做完了還沒開始，現在卡在哪？")
            && cnt(&f("7"), "\treply\t\t\t巡邏：") == 2
            && cnt(&f("7"), "巡邏：問的事還沒有回") == 0,
        &[&p, &log],
    );
    t.w(&lg, "");
    let p = okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    t.check(
        "office patrol --nudge again within the idle window: still listed (a patrol is no sign of life), not said again",
        p.lines().filter(|x| x.starts_with("#7 ")).count() == 2 && t.read(&lg).is_empty() && cnt(&f("7"), "\t巡邏：") == 2,
        &[&p],
    );
    let ls = fhc.join("ls.json");
    let pd = conf.join("notes/pending");
    t.w(&ls, r#"{"terminals":[{"address":"far9/t1p","agent":"claude-code","cwd":"/srv/x","state":"live","status":"blocked","turn":0,"where":"主機 / 5"},{"address":"t8","agent":"claude-code","state":"live","status":"blocked","turn":3,"where":"y"}]}"#);
    t.env("KIT_STUCK_MIN", "0");
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let psf = pd.join("stuck-far9-t1p");
    let s1 = t.read(&psf);
    let s8 = pd.join("stuck-t8").exists();
    let lp = "/很長的資料夾".repeat(12);
    t.w(&ls, format!(r#"{{"terminals":[{{"address":"macbook-air-of-someone/t16q","agent":"claude-code","cwd":"{lp}","state":"live","status":"blocked","turn":0,"where":"中文的空間名稱 / 很長很長的分頁名稱"}}]}}"#));
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let sl = t.read(&pd.join("stuck-macbook-air-of-someone-t16q"));
    t.w(&ls, r#"{"terminals":[]}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let _ = std::fs::remove_file(&ls);
    t.check(
        "office patrol: an agent stuck at its first prompt (hc: blocked, turn 0) KIT_STUCK_MIN minutes: a kit pending naming the machine and cell, steps with hc attach <cell> to copy (a background cell is drawn nowhere); one already talking is not; gone when it moves on; a long folder and Chinese cell name: a shorter question, still asked (#213, t1h)",
        s1.contains("要你按：far9/t1p 的 claude-code 開起來就停在第一個提示")
            && s1.contains("\tstep\t在任一個終端機貼上這行，接到那一格\thc attach far9/t1p\t")
            && !s8
            && !psf.exists()
            && !conf.join("notes/stuck/stuck-far9-t1p").exists()
            && sl.contains("要你按：macbook-air-of-someone/t16q")
            && !sl.contains("很長的資料夾"),
        &[&s1, &sl],
    );
    let gj = fhc.join("get.json");
    t.w(&ls, r#"{"terminals":[{"address":"far9/t1h","agent":"claude-code","cwd":"/home/x","state":"live","status":"blocked","turn":1193}]}"#);
    t.w(&gj, r#"{"status": {"kind": "permission", "msg": "trust this folder", "state": "blocked"}}"#);
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let sr = pd.join("stuck-far9-t1h").exists();
    t.w(&gj, r#"{"status": {"kind": "permission", "msg": "Allow Bash?", "state": "blocked"}}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let sa = pd.join("stuck-far9-t1h").exists() || pd.join("prompt-far9-t1h").exists();
    t.env("KIT_PROMPT_MIN", "0");
    okh(t, at, &fhc, &["office", "patrol"]);
    let pp = t.read(&pd.join("prompt-far9-t1h"));
    let _ = std::fs::remove_file(pd.join("prompt-far9-t1h"));
    okh(t, at, &fhc, &["office", "patrol"]);
    let pr = pd.join("prompt-far9-t1h").exists();
    // (#939 12/22: home/t1r at Claude's usage limit menu was asked about as a permission to allow) its menu up: the question is
    // taken back and not put again; the same words higher up, another prompt below them: asked
    let (mk, scr0) = (conf.join("notes/stuck/prompt-far9-t1h"), fhc.join("screen.txt"));
    let _ = std::fs::remove_file(&mk);
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let m0 = pd.join("prompt-far9-t1h").exists();
    t.w(&scr0, "You've hit your weekly limit · resets Dec 26, 10am\n What do you want to do?\n ❯ 1. Stop and wait for limit to reset\n   2. Upgrade your plan\n");
    for _ in 0..3 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let m1 = pd.join("prompt-far9-t1h").exists() || mk.exists();
    t.w(&scr0, " ❯ 1. Stop and wait for limit to reset\n Do you want to run this?\n ❯ 1. Yes\n   2. No\n");
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let m2 = pd.join("prompt-far9-t1h").exists();
    let _ = std::fs::remove_file(&scr0);
    t.check(
        "office patrol: a cell at Claude's usage limit menu (blocked) is not asked about as a permission prompt; one asked before is taken back (#939)",
        m0 && !m1 && m2,
        &[&m0.to_string(), &m1.to_string(), &m2.to_string()],
    );
    t.unenv("KIT_PROMPT_MIN");
    let _ = std::fs::remove_file(&ls);
    let _ = std::fs::remove_file(&gj);
    okh(t, at, &fhc, &["office", "patrol"]);
    let pg = pd.join("prompt-far9-t1h").exists() || conf.join("notes/stuck/prompt-far9-t1h").exists();
    t.check("office patrol: a resumed agent (turn 1193) at the trust prompt (hc get: msg trust this folder) is asked too; a permission prompt mid-talk is not before KIT_PROMPT_MIN (10) minutes, then asked as one (#213; #589: a cell waited 5 hours on one), not asked again once put (kept on the cards' machine, not here: #492 prompt-t2), gone when it moves on", sr && !sa && pp.contains("要你按：far9/t1h 的 claude-code 停在權限提示") && pp.contains("hc attach far9/t1h") && !pr && !pg, &[&sr, &sa, &pp, &pr, &pg]);
    // (#492 12/19) a cell at its prompt still saying working (a shell of its own running): hc holds its messages; held an hour: a
    // question to type one line there (home/t2: 39 held 4 hours); a long turn with no shell: not; gone once they went in
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"working","turn":4452,"where":"主機 / 1"}]}"#);
    t.w(&gj, r#"{"held": {"count": 39, "oldest_s": 14000}, "status": {"msg": "", "state": "working"}}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let h0 = pd.join("held-far9-t2").exists();
    // (no shell said, but working 3 hours without a break: asked too, in its own words)
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() - 3 * 3600 * 1000;
    t.w(&gj, &format!(r#"{{"held": {{"count": 35, "oldest_s": 30000}}, "status": {{"state": "working"}}, "status_ms": {ms}}}"#));
    // (#492 12/20: its screen moving, digits aside: working, not asked; standing KIT_HELD_STILL_MIN: asked)
    t.env("KIT_HELD_STILL_MIN", "0");
    let scr = fhc.join("screen.txt");
    t.w(&scr, "⏺ Bash(make)\n· Working… (12m 3s)\n");
    okh(t, at, &fhc, &["office", "patrol"]);
    t.w(&scr, "⏺ Bash(make)\n  ⎿  ok\n⏺ Read(x)\n· Working… (14m 9s)\n");
    okh(t, at, &fhc, &["office", "patrol"]);
    let hm = pd.join("held-far9-t2").exists();
    t.w(&scr, "⏺ Bash(make)\n  ⎿  ok\n⏺ Read(x)\n· Working… (51m 40s)\n");
    okh(t, at, &fhc, &["office", "patrol"]);
    t.unenv("KIT_HELD_STILL_MIN");
    let _ = std::fs::remove_file(&scr);
    let hl = t.read(&pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(conf.join("notes/stuck/held-far9-t2"));
    // (#693 blocked at a menu that is no permission: said to the channel, once; a permission: jay's question only)
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"blocked","turn":4453,"where":"主機 / 1"}]}"#);
    t.w(&gj, r#"{"held": {"count": 40, "oldest_s": 8300}, "status": {"msg": "dialog open", "state": "blocked"}}"#);
    let said = |t: &mut Ctx| okh(t, at, &fhc, &["task", "list", "--all"]).text().matches("far9/t2 停在畫面上的選單").count();
    t.w(&scr, " Do you want to proceed?\n ❯ 1. Yes\n   2. No\n");
    okh(t, at, &fhc, &["office", "patrol"]);
    let mp = said(t);
    t.w(&scr, "❯ claude --resume x\n  Claude has a suggestion for you.\n");
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let mm = said(t);
    let _ = std::fs::remove_file(&scr);
    t.check("office patrol: a Claude stopped at a menu (no permission) with messages held over an hour is said once (#693)", mp == 0 && mm == 1, &[&mp.to_string(), &mm.to_string()]);
    // (done at its prompt, held anyway: hc cannot type there (a root program): asked, no 2 hours to wait)
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"done","turn":4453,"where":"主機 / 1"}]}"#);
    t.w(&gj, r#"{"held": {"count": 35, "oldest_s": 30000}, "status": {"state": "done"}}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let hd = t.read(&pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(conf.join("notes/stuck/held-far9-t2"));
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"working","turn":4452,"where":"主機 / 1"}]}"#);
    t.w(&gj, r#"{"held": {"count": 39, "oldest_s": 14000}, "status": {"msg": "1 shell still running", "state": "working"}}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let hq = t.read(&pd.join("held-far9-t2"));
    // (the same trip asked again from a card: not put; another cell whose name starts the same: put)
    let dwo = okh(t, at, &fhc, &["pending", "add", "要你同意：far9/t2 閒著叫不醒，請到那一格打一句「看卡」", "--id", "wake", "--no-task", "整台", "--choice", "好", "--by-hand", "root 的格別格打不進去"]);
    let dc = okh(t, at, &fhc, &["pending", "add", "要你同意：far9/t2c 閒著叫不醒", "--id", "wakec", "--no-task", "整台", "--choice", "好"]);
    // (only a trip to type there: one without --by-hand, one to sign, a 驗收 naming that cell are put)
    let keep = [
        vec!["要你同意：far9/t2 換一份登入", "--id", "k1", "--no-task", "整台", "--choice", "好"],
        vec!["要你簽：root 的格（far9/t2）換登入", "--id", "k2", "--no-task", "整台", "--choice", "好", "--sign", "--by-hand", "要指紋"],
        vec!["驗收：far9/t2 自己看卡", "--id", "k3", "--no-task", "整台", "--choice", "通過", "--by-hand", "看那一格", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t"],
    ]
    .iter()
    .map(|v| {
        let a: Vec<&str> = ["pending", "add"].into_iter().chain(v.iter().copied()).collect();
        okh(t, at, &fhc, &a);
        let k = pd.join(v[2]).exists();
        let _ = std::fs::remove_file(pd.join(v[2]));
        k
    })
    .collect::<Vec<bool>>();
    let keep = format!("{keep:?}");
    let dw = (dwo.has("已經有一題 held-far9-t2 請站長到 far9/t2 打一句"), pd.join("wake").exists(), pd.join("wakec").exists(), dc);
    let _ = std::fs::remove_file(pd.join("wakec"));
    t.w(&gj, r#"{"status": {"msg": "1 shell still running", "state": "working"}}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let hg = pd.join("held-far9-t2").exists() || conf.join("notes/stuck/held-far9-t2").exists();
    // (#492 12/20) done at its prompt with a turn ended since the oldest was held: root's cell (hc keeps others' words out of it):
    // not asked; any other: asked
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"done","turn":4460,"where":"主機 / 1"}]}"#);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() - 600 * 1000;
    t.w(&gj, &format!(r#"{{"held": {{"count": 6, "oldest_s": 4000}}, "status": {{"state": "done"}}, "status_ms": {ms}}}"#));
    okh(t, at, &fhc, &["office", "patrol"]);
    let hn = t.read(&pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(pd.join("held-far9-t2"));
    let _ = std::fs::remove_file(conf.join("notes/stuck/held-far9-t2"));
    let (ocf, rl) = (conf.join("office.conf"), conf.join("held-roles"));
    let oc = t.read(&ocf);
    t.w(&rl, "far9/t2 server-root *\n");
    t.w(&ocf, format!("{oc}approvers={}\n", rl.display()));
    okh(t, at, &fhc, &["office", "patrol"]);
    let hr = pd.join("held-far9-t2").exists();
    // (at its prompt, a shell of its own still running: hc says working)
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","agent":"claude-code","state":"live","status":"working","turn":4461,"where":"主機 / 1"}]}"#);
    t.w(&gj, &format!(r#"{{"held": {{"count": 8, "oldest_s": 4000}}, "status": {{"msg": "2 shells still running", "state": "working"}}, "status_ms": {ms}}}"#));
    okh(t, at, &fhc, &["office", "patrol"]);
    let hr = hr || pd.join("held-far9-t2").exists();
    t.w(&ocf, oc);
    // (its agent went on elsewhere, a bash there now: the cards' messages held over an hour taken out and said on the card, kept
    // when younger or of no card; nothing asked of jay)
    t.w(&ls, r#"{"terminals":[{"address":"far9/t2","state":"live","where":"主機 / 1"}]}"#);
    let sh = |old: i64| format!(r#"{{"foreground": {{"name": "bash"}}, "held": {{"count": 3, "oldest_s": {old}}}, "queued": [{{"key": "task:7:1:14", "text": "請補一句"}}, {{"key": "mine", "text": "x"}}, {{"key": "task:7:2:9", "text": "請裝 866"}}]}}"#);
    t.w(&lg, "");
    t.w(&gj, &sh(600));
    okh(t, at, &fhc, &["office", "patrol"]);
    let (u0, n0) = (t.read(&lg), cnt(&f("7"), "現在是一般 shell"));
    t.w(&gj, &sh(4000));
    okh(t, at, &fhc, &["office", "patrol"]);
    let u01 = t.read(&lg);
    okh(t, at, &fhc, &["office", "patrol"]);
    let (u1, c7) = (t.read(&lg), t.read(&f("7")));
    let uq: Vec<&str> = u1.lines().filter(|l| l.starts_with("unqueue ") && !l.contains("--help")).collect();
    t.check(
        "office patrol: done at its prompt with a turn ended since: root's cell no question, another cell asked; a cell that is a shell two patrols in a row: its cards' messages held over an hour taken out of the queue, each on its card; younger ones and one of no card stay (#492 home/t2)",
        hn.contains("停在輸入框，Herdr 卻打不進去") && !hr && !u01.contains("unqueue far9") && !u0.contains("unqueue far9") && n0 == 0 && uq == ["unqueue far9/t2 --key task:7:1:14", "unqueue far9/t2 --key task:7:2:9"]
            && c7.contains("巡邏：far9/t2 現在是一般 shell，這 2 則沒送到，已從它的佇列拿掉：請補一句｜請裝 866。") && !pd.join("held-far9-t2").exists(),
        &[&hn, &hr, &u0, &u01, &u1, &c7],
    );
    let _ = std::fs::remove_file(&ls);
    let _ = std::fs::remove_file(&gj);
    t.check(
        "office patrol: a cell whose messages hc held an hour while it says a shell still runs: a question naming it, since when (no count: it goes stale), where to click; a long turn with no shell: none, unless working 2 hours without a break and its screen (digits aside) stood still KIT_HELD_STILL_MIN minutes; done at its prompt and held anyway (hc cannot type there): asked; none held: gone (#492 home/t2); another question sending jay to type in that cell: not put, one for t2c, one without --by-hand, to sign or a 驗收: put",
        dw.0 && !dw.1 && dw.2 && keep == "[true, true, true]" && !h0 && !hm && hl.contains("far9/t2 一直報在忙，別格的訊息從 ") && hd.contains("far9/t2 停在輸入框，Herdr 卻打不進去") && hq.contains("far9/t2") && hq.contains("的訊息從 ") && hq.contains(" 起送不進去") && !hq.contains("39 則") && hq.contains("點開「主機 / 1」") && !hg,
        &[&h0, &hm, &hl, &hd, &hq, &hg, &dw.3, &dwo, &keep],
    );
    // (#633) Claude's Notification hook (permission_prompt): the question KIT_PROMPT_MIN minutes on (0: now), not at the patrol;
    // the cell already moved on when it looks: none; the patrol closes a hook's question once the cell moves on
    t.w(&ls, r#"{"terminals":[{"address":"t9","agent":"claude-code","cwd":"/home/x","state":"live","status":"blocked","turn":40},{"address":"t9b","agent":"claude-code","state":"live","status":"working","turn":40}]}"#);
    // (named <machine>/<tab> as the patrol names it, on the cards' machine too: one question, t1h)
    let oc = conf.join("office.conf");
    let oc0 = std::fs::read(&oc).ok();
    t.w(&oc, &format!("{}machine=m8\n", oc0.as_deref().map(String::from_utf8_lossy).unwrap_or_default()));
    t.env("KIT_PROMPT_MIN", "0");
    t.env("HC_TERMINAL_ID", "t9");
    let h1 = okh(t, at, &fhc, &["office", "patrol", "--stuck-hook"]);
    let ph = t.read(&pd.join("prompt-m8-t9"));
    t.env("HC_TERMINAL_ID", "t9b");
    let h2 = okh(t, at, &fhc, &["office", "patrol", "--stuck-hook"]);
    let pb = pd.join("prompt-m8-t9b").exists();
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_PROMPT_MIN");
    let nf = t.read(conf.join("notes/stuck/prompt-m8-t9")).contains("\nasked"); // (the patrol closes it from there)
    // (a patrol round while t9 still waits at it: the hook's question kept, not a second one)
    okh(t, at, &fhc, &["office", "patrol"]);
    let pk = pd.join("prompt-m8-t9").exists() && !pd.join("prompt-t9").exists();
    t.w(&ls, r#"{"terminals":[]}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let pg2 = pd.join("prompt-m8-t9").exists();
    match &oc0 { Some(b) => t.w(&oc, b), None => { let _ = std::fs::remove_file(&oc); } }
    let _ = std::fs::remove_file(&ls);
    t.check(
        "office patrol --stuck-hook (Claude's Notification hook, permission_prompt): KIT_PROMPT_MIN minutes on, the question that the cell waits at a permission prompt, not at the next patrol; a cell no longer at it by then: none (the hook's event gone stale); kept while it still waits there, closed once the cell moves on (#633)",
        h1.rc == 0 && h1.text().trim() == "{}" && ph.contains("要你按：m8/t9 的 claude-code 停在權限提示") && ph.contains("hc attach m8/t9") && nf && pk
            && h2.rc == 0 && !pb && !pg2,
        &[&h1, &h2, &ph],
    );
    t.unenv("KIT_STUCK_MIN");
    t.w(&ls, r#"{"terminals":[{"address":"t6f","agent":"claude-code","state":"live","status":"error","turn":9},{"address":"far9/t18","agent":"claude-code","state":"live","status":"error","turn":4},{"address":"t7","agent":"claude-code","state":"live","status":"idle","turn":2}]}"#);
    // (far9/t18 a Windows cell: its kit has no account rotation, so it is asked about here)
    t.w(&gj, r#"{"cwd": "C:\\Users\\x", "status": {"app": "claude-code", "msg": "You've hit your weekly limit · resets Dec 10, 10pm (Asia/Taipei)", "state": "error"}}"#);
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let sm = t.read(&pd.join("limit"));
    t.w(&ls, r#"{"terminals":[]}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let sn = pd.join("limit").exists();
    t.check(
        "office patrol: agents out of Claude usage (hc: error, msg …limit · resets …): one question naming them and when it resets, with how to switch the account; gone when none is left (#236)",
        sm.contains("要你知道：t6f、far9/t18 的 Claude 用完額度停了（Dec 10, 10pm (Asia/Taipei)）") && sm.contains("/login") && sm.contains("kit 換不了帳號") && !sm.contains("t7") && !sn,
        &[&sm],
    );
    // (#633, jay 12/18 「這個不對啊 都要自動了」) t6f a Claude tab kit opened with an account set up here: kit moves it (patrol,
    // StopFailure hook), no question; far9/t18 on Linux: its own machine's patrol does; once no account is left here (the switch
    // did not come) t6f is asked about again
    t.w(&ls, r#"{"terminals":[{"address":"t6f","agent":"claude-code","state":"live","status":"error","turn":9},{"address":"far9/t18","agent":"claude-code","state":"live","status":"error","turn":4}]}"#);
    t.w(&gj, r#"{"cwd": "/home/x", "status": {"app": "claude-code", "msg": "You've hit your weekly limit · resets Dec 10, 10pm (Asia/Taipei)", "state": "error"}}"#);
    t.w(&conf.join("tabs/t6f/tab.tsv"), "tool\tclaude\n");
    let slot = conf.join("secret").join("claude-oauth-2");
    t.w(&slot, "x\n");
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let sk = pd.join("limit").exists();
    let _ = std::fs::remove_file(&slot);
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let sa = t.read(&pd.join("limit"));
    let _ = std::fs::remove_file(conf.join("tabs/t6f/tab.tsv"));
    t.w(&ls, r#"{"terminals":[]}"#);
    okh(t, at, &fhc, &["office", "patrol"]);
    let _ = std::fs::remove_file(&ls);
    let _ = std::fs::remove_file(&gj);
    t.check(
        "office patrol: a kit-opened Claude tab with an account left here and another Linux machine's cell are not asked about (kit switches them); with no account left the tab is again (#633)",
        !sk && sa.contains("要你知道：t6f 的 Claude 用完額度停了") && !sa.contains("far9"),
        &[&sk, &sa],
    );
    t.w(&ls, r#"{"terminals":[{"address":"t6f","agent":"claude-code","state":"live","status":"error","turn":9}]}"#);
    t.w(&gj, r#"{"status": {"app": "claude-code", "msg": "Autocompact is thrashing: the context refilled to the limit within 3 turns of the previous compact, 3 times in a row.", "state": "error"}}"#);
    for _ in 0..2 {
        okh(t, at, &fhc, &["office", "patrol"]);
    }
    let st = pd.join("limit").exists();
    let _ = std::fs::remove_file(&ls);
    let _ = std::fs::remove_file(&gj);
    t.check("office patrol: an error saying 「…refilled to the limit」 (autocompact thrashing, no 「resets」) is no usage limit: no question (#492: home/t2 was told to /login)", !st, &[&st]);
    let e1 = oj(t, at, &["office", "patrol", "--idle", "x", "--json"]);
    let e2 = ok(t, at, &["office", "patrol", "extra"]);
    let e3 = ok(t, at, &["office", "patrol", "--idle"]);
    let e4 = ok(t, at, &["office", "patrol", "--idle", "1234567"]);
    t.check(
        "office patrol: --idle not digits, too big, missing; a word: refused",
        e1.rc != 0 && jp(e1.text())["error"]["code"].s() == "usage" && e2.rc != 0 && e3.rc != 0 && e4.rc != 0,
        &[&e1, &e2, &e3, &e4],
    );
    // (kit api, kit help: no AGENTKIT_CONFIG, from T, as lib.sh's kit)
    t.unenv("AGENTKIT_CONFIG");
    t.cd(&tt);
    let a = t.kit_out(&["api"]);
    let h = t.kit(&["help"]);
    t.check(
        "api: 1.78; help has kit office",
        a.text() == "1.78" && h.lines().any(|x| x.starts_with("  kit office say ")) && h.lines().any(|x| x.starts_with("  kit office patrol ")),
        &[&a],
    );
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "say", "登入頁改好了。"]);
    let log = cat(t, &lg);
    t.check(
        "office say: a sentence already ending in 。: no second 。",
        log.lines().any(|x| rx(" t3 [#office #{n}] 新的一句話：登入頁改好了。照辦公室流程：", x, false)),
        &[&log],
    );
    // the same said again (the Kit panel's 接不回 each minute, #94): on the card still open or done in the last 30 minutes, no new card, nothing to the boss
    t.w(&lg, "");
    let n1 = tsvs(&td).len();
    let d1 = ojh(t, at, &fhc, &["office", "say", "登入頁改好了。", "--json"]);
    let d2 = ojh(t, at, &fhc, &["office", "say", "--tab", "t7", "登入頁改好了。"]);
    let j1 = jp(d1.text());
    let dn = j1["id"].n().to_string();
    let log = cat(t, &lg);
    t.check(
        "office say: the same sentence again: on its card (again), no new card, no hc; from another tab (--tab): a new card",
        j1["again"] == J::Bool(true)
            && j1["from"].is_null()
            && cut(&last(&f(&dn)), &[2, 5]) == "reply\t登入頁改好了。"
            && d2.lines().any(|x| x.starts_with("開了任務 #"))
            && tsvs(&td).len() == n1 + 1
            && log.lines().filter(|x| x.contains("新的一句話：登入頁改好了。")).count() == 1,
        &[&d1, &d2, &log],
    );
    // ---------- patrol: a meeting waiting for replies (kit 0.27.0, kit api 1.32) ----------
    t.w(&f("20"), format!("{o}\tnew\t\t\t開會的\toffice\n{o}\tmeet\t\t\t用哪個？\tdev,boss\n{o}\treply\tboss\tt3\t用 A\t\n"));
    let p1 = oj(t, at, &["office", "patrol", "--json"]);
    let p2 = ok(t, at, &["office", "patrol"]);
    let p3 = oj(t, at, &["office", "patrol", "--idle", "600", "--json"]);
    let id_is = |n: i64| move |x: &J| num(&x["id"], n);
    t.check(
        "office patrol: a meeting open the idle window with an agent not replied (meet, since: when it began)",
        sel(&jp(p1.text())["stuck"], id_is(20)) == jr(r#"[{"id":20,"why":"meet","since":@O@000,"text":"用哪個？","nudged":0,"escalated":false}]"#, &oo)
            && p2.lines().any(|x| x == "#20 會議等回覆（3 小時前起）：用哪個？")
            && sel(&jp(p3.text())["stuck"], id_is(20)) == jp("[]")
            && jp(p3.text()).ok(),
        &[&p1, &p2, &p3],
    );
    t.w(&lg, "");
    let p = okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let log = cat(t, &lg);
    t.check(
        "office patrol --nudge: a meeting: a notice line, its question again to the agents not replied only",
        rxl(&log, "send --json --queue --key task:20:{n}:4 --ttl {n} t7 [#office #20] 開會：用哪個？請用 kit task say 20 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。沒有終端機就用 kit-task 的 reply，卡號 20。")
            && !log.contains(" t3 ")
            && cut(&last(&f("20")), &[2, 5, 6]) == "notice\t巡邏：會議等回覆，現在卡在哪？\tdev"
            && p.lines().any(|x| x == "任務 #20 會議 #1 再問一次：用哪個？")
            && p.lines().any(|x| x == "  問 dev（送給 t7）"),
        &[&p, &log],
    );
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let log = cat(t, &lg);
    t.check("office patrol --nudge again within the window: the meeting not asked again", !log.contains("#20]") && cnt(&f("20"), "\t巡邏：") == 1, &[&log]);
    app(t, &f("20"), &format!("{o}\tmeetend\t\t\t用 A\t1\n"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check("office patrol: a closed meeting: not listed", jp(p.text()).ok() && sel(&jp(p.text())["stuck"], id_is(20)) == jp("[]"), &[&p]);
    // ---------- patrol: nudged twice in a row with nothing else on the card since: the third to the supervisor (kit 0.31.5, kit api 1.41) ----------
    let pn = format!("{o}\treply\t\t\t巡邏：很久沒有動靜，現在卡在哪？\t");
    t.w(&f("21"), format!("{o}\tnew\t\t\t沒人動\toffice\n{o}\ttake\tdev\tt7\t\t\n{pn}\n{o}\treply\tdev\tt7\t在做\t\n{pn}\n{pn}\n"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let o2 = cat(t, &lg);
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    t.check(
        "office patrol: nudged twice in a row (a line from the taker starts over): nudged 2, escalated; --nudge: to the supervisor (boss), not the taker; not again within the window",
        sel(&jp(p.text())["stuck"], id_is(21)) == jr(r#"[{"id":21,"why":"idle","since":@O@000,"text":"沒人動","nudged":2,"escalated":true}]"#, &oo)
            && !o2.is_empty()
            && o2.lines().all(|x| rx("send --json --queue --key task:21:patrol --ttl {n} t3 [#office #21] 巡邏：#21 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定", x, true))
            && cut(&last(&f("21")), &[2, 6]) == "reply\tboss"
            && t.read(&lg).is_empty(),
        &[&p, &o2],
    );
    // (#492) handed to the supervisor 3 hours ago and nothing else on the card since: not handed again until a day has passed
    let pe = format!("{o}\treply\tboss\t\t巡邏：#24 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定\t");
    t.w(&f("24"), format!("{o}\tnew\t\t\t沒人動\toffice\n{o}\ttake\tdev\tt7\t\t\n{pn}\n{o}\treply\tdev\tt7\t在做\t\n{pn}\n{pn}\n{pe}\n"));
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let o4 = cat(t, &lg);
    t.check("office patrol --nudge: handed to the supervisor 3 hours ago: not again within a day", !o4.contains("task:24:"), &[&o4]);
    drop(std::fs::remove_file(f("24")));
    // (#492) an action given and not moved, asked twice with others' lines on the card between: the third to the supervisor; handed
    // over 3 hours ago: not again within a day; its owner spoke after the two: asked itself again
    let (pq, other) = (format!("{o}\treply\t\t\t巡邏：行動 #1 派了還沒動，現在卡在哪？\tdev"), format!("{o}\tnote\tqa\tt9\t別的事做到一半\t"));
    let head = format!("{o}\tnew\t\t\t挑範例\toffice\n{o}\tact\tboss\tt3\t挑三個\t|dev\n{pq}\n{other}\n{pq}\n{other}\n");
    let mut asks = Vec::new();
    for x in ["", "巡邏：#26 提醒 dev 2 次都沒動（行動 #1 派了還沒動：挑三個），請改派或決定", "在挑了"] {
        let l = match x {
            "" => String::new(),
            "在挑了" => format!("{l}\treply\tdev\tt7\t{x}\t\n{l}\twait\tdev\tt7\ton:x26\t1|\n{m}\tmet\t\t\ton:x26\t1|done|\n", l = o + 60, m = o + 120),
            _ => format!("{o}\treply\tboss\t\t{x}\t\n{other}\n"),
        };
        t.w(&f("26"), format!("{head}{l}"));
        t.w(&lg, "");
        okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
        asks.push(cat(t, &lg).lines().filter(|l| l.contains("task:26:")).map(str::to_string).collect::<Vec<_>>().join("\n"));
    }
    // (#693) its cell at work now: not handed over; at rest again: handed over, as above
    let gj = fhc.join("get.json");
    t.w(&f("26"), format!("{o}\tnew\t\t\t挑範例\toffice\n{o}\tact\tboss\tt3\t挑三個\t|t7\n{0}\n{0}\n", pq.replace("\tdev", "\tt7")));
    let mut busy = Vec::new();
    for st in ["working", "idle"] {
        t.w(&gj, format!(r#"{{"state": "live", "status": {{"state": "{st}"}}}}"#));
        t.w(&lg, "");
        okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
        busy.push(cat(t, &lg).lines().filter(|l| l.contains("task:26:")).map(str::to_string).collect::<Vec<_>>().join("\n"));
    }
    drop(std::fs::remove_file(&gj));
    t.check("office patrol --nudge: asked twice, its cell at work: not said to be not moving to the supervisor till it rests (#693)", busy[0].is_empty() && busy[1].contains("#26 提醒 t7 2 次都沒動"), &[&busy[0], &busy[1]]);
    t.check(
        "office patrol --nudge: an action not moved, asked twice, others' lines on the card between: to the supervisor, once in a day; moved since: its owner asked, counted anew",
        asks[0].contains(" t3 [#office #26] 巡邏：#26 提醒 dev 2 次都沒動（行動 #1 派了還沒動：挑三個），請改派或決定") && asks[1].is_empty() && asks[2].contains(" t7 [#office #26] 巡邏：行動 #1 派了還沒動，現在卡在哪？"),
        &[&asks[0], &asks[1], &asks[2]],
    );
    drop(std::fs::remove_file(f("26")));
    // (#693, #1265) the action's cell on a machine hc can't reach: never asked, said on the card once a day; off over a day: the
    // supervisor, once a day; asked twice before: the same
    let head = format!("{o}\tnew\t\t\t在那台看\toffice\n{o}\tact\tboss\tt3\t跑一次\t|off/t9\n");
    let off = "巡邏：行動 #1 派了還沒動，off/t9 那台（off）連不上，連上了再問";
    let mut away = Vec::new();
    for l in [String::new(), format!("{0}\n{0}\n", pq.replace("\tdev", "\toff/t9")), format!("{}\tnotice\t\t\t{off}\t\n", o - 86400)] {
        t.w(&f("26"), format!("{head}{l}"));
        for _ in 0..2 {
            t.w(&lg, "");
            okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
            away.push(format!("{}|{}", cnt(&f("26"), off), cat(t, &lg).lines().filter(|l| l.contains("task:26:")).collect::<Vec<_>>().join("\n")));
        }
    }
    drop(std::fs::remove_file(f("26")));
    t.check(
        "office patrol --nudge: an action of a cell whose machine can't be reached: not asked, a line on the card once a day; off over a day: the supervisor, once",
        away[..4].iter().all(|x| x == "1|")
            && away[4].starts_with("2|") && away[4].contains(" t3 [#office #26] 巡邏：行動 #1 派了還沒動，off/t9 那台（off）連不上超過一天，請改派或決定")
            && away[5] == "2|",
        &[&away.join("\n")],
    );
    // (#150) office.conf patrol_nudge=M: the patrol without --nudge (the Kit mod's) nudges too, once in M minutes
    let (ocf, stamp) = (conf.join("office.conf"), td.join(".patrol-nudge"));
    let oc0 = std::fs::read(&ocf).ok();
    app(t, &ocf, "\npatrol_nudge=30\n");
    t.w(&f("22"), format!("{o}\tnew\t\t\t沒人動\toffice\n{o}\ttake\tdev\tt7\t\t\n"));
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol"]);
    let n1 = cat(t, &lg);
    t.w(&f("23"), format!("{o}\tnew\t\t\t也沒人動\toffice\n{o}\ttake\tdev\tt7\t\t\n"));
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol"]);
    t.check(
        "office patrol, patrol_nudge=30: nudges without --nudge (a stamp in notes/tasks); again within 30 minutes: not",
        n1.contains("task:22:patrol") && stamp.is_file() && !t.read(&lg).contains("task:23:"),
        &[&n1],
    );
    match oc0 {
        Some(b) => t.w(&ocf, b),
        None => drop(std::fs::remove_file(&ocf)),
    }
    let _ = std::fs::remove_file(&stamp);

    // ---------- kit channel: a channel is a project, the repos it covers and its members (kit 0.30.0, kit api 1.37) ----------
    let ch = of.join("chan");
    let (cw, chc) = (ch.join("Quark.Tech"), ch.join("conf"));
    mkd(&cw);
    t.git(&cw, &["init", "-q"]);
    let occ = chc.join("office.conf");
    t.w(&occ, "boss=boss\r\n");
    let kc = At { cwd: &cw, conf: &chc };
    let o1 = ok(t, kc, &["channel", "set", "qt-app", "--repo", "qt-app", "--repo", "quark-tech", "--agent", "t7f", "--agent", "home/t1p"]);
    let o2 = oj(t, kc, &["channel", "join", "qt-app", "--agent", "dev", "--json"]);
    ok(t, kc, &["channel", "join", "qt-app", "--agent", "t7f"]);
    ok(t, kc, &["channel", "leave", "qt-app", "--agent", "home/t1p"]);
    ok(t, kc, &["channel", "set", "herdr", "--repo", "herdr-jay", "--agent", "dev"]);
    let j2 = jp(o2.text());
    let oc = cat(t, &occ);
    t.check(
        "channel set, join, leave: office.conf lines (the other lines kept, CRLF too), each member once",
        o1.rc == 0
            && o1.text() == "頻道 #qt-app：repo qt-app、quark-tech；成員 t7f、home/t1p"
            && j2["name"].s() == "qt-app"
            && j2["agents"] == jp(r#"["t7f","home/t1p","dev"]"#)
            && oc == "boss=boss\r\nchannel.qt-app.repos=qt-app,quark-tech\nchannel.qt-app.agents=t7f,dev\nchannel.herdr.repos=herdr-jay\nchannel.herdr.agents=dev",
        &[&o1, &o2, &oc],
    );
    let o = oj(t, kc, &["task", "new", "在 quark-tech 開的", "--json"]);
    ok(t, kc, &["task", "new", "別的", "--channel", "other"]);
    t.check("task new in a git repo a channel's repos= has: that channel", jp(o.text())["channel"].s() == "qt-app", &[&o]);
    let o = oj(t, kc, &["channel", "list", "--json"]);
    let o2 = oj(t, kc, &["channel", "list"]);
    let c = jp(o.text())["channels"].clone();
    t.check(
        "channel list: by name, the ones only on tasks too, tasks by state",
        picks(&c, &["name"]) == jp(r#"[["herdr"],["other"],["qt-app"]]"#)
            && c.arr().iter().all(|x| x.keys() == ["name", "repos", "agents", "configured", "tasks", "lead", "lead_tab"])
            && c[2] == jp(r#"{"name":"qt-app","repos":["qt-app","quark-tech"],"agents":["t7f","dev"],"configured":true,"tasks":{"new":1,"doing":0,"review":0,"verify":0,"done":0},"lead":"t7f","lead_tab":null}"#)
            && picks(&c, &["lead"]) == jp(r#"[["dev"],["boss"],["t7f"]]"#)
            && c[1]["configured"] == J::Bool(false)
            && c[1]["agents"] == jp("[]")
            && num(&c[1]["tasks"]["new"], 1)
            && o2.text() == "#herdr　repo：herdr-jay　成員：dev　負責：dev　任務：沒有\n#other（還沒設定）　負責：boss　任務：new 1\n#qt-app　repo：qt-app、quark-tech　成員：t7f、dev　負責：t7f　任務：new 1",
        &[&o, &o2],
    );
    let o = oj(t, kc, &["channel", "list", "--agent", "dev", "--json"]);
    let o2 = oj(t, kc, &["channel", "list", "--agent", "nobody", "--json"]);
    t.check(
        "channel list --agent: the channels it is a member of (several)",
        picks(&jp(o.text())["channels"], &["name"]) == jp(r#"[["herdr"],["qt-app"]]"#) && o2.text() == r#"{"channels": []}"#,
        &[&o, &o2],
    );
    let e1 = oj(t, kc, &["channel", "set", "Bad", "--json"]);
    let e2 = oj(t, kc, &["channel", "leave", "nope", "--agent", "dev", "--json"]);
    let r3 = ok(t, kc, &["channel", "join", "qt-app"]).rc;
    let r4 = ok(t, kc, &["channel", "set", "x", "--agent", "a,b"]).rc;
    let r5 = ok(t, kc, &["channel", "set", "x", "--repo", "My.Repo"]).rc;
    t.check(
        "channel: a bad name (usage), leave a channel not set (not_found), join without --agent, a,b, a repo not lowercase: refused",
        jp(e1.text())["error"]["code"].s() == "usage" && e1.rc != 0 && jp(e2.text())["error"]["code"].s() == "not_found" && e2.rc != 0 && r3 != 0 && r4 != 0 && r5 != 0 && !t.read(&occ).contains("channel.x"),
        &[&e1, &e2, &r3, &r4, &r5],
    );
    t.unenv("AGENTKIT_CONFIG");
    t.cd(&tt);
    let h = t.kit(&["help"]);
    t.check(
        "help has kit channel",
        h.lines().any(|x| x.starts_with("  kit channel list ")) && h.lines().any(|x| x.starts_with("  kit channel join|leave ")),
        &[&h],
    );
    let a = oj(t, kc, &["channel", "list", "--json"]);
    let b = oj(t, kc, &["status", "--json"]);
    let bj = jp(b.text());
    let ks = bj.keys();
    t.check(
        "status --json: channels after office, each as kit channel list --json has it (kit 0.31.0, kit api 1.38)",
        ks.iter().position(|x| *x == "office").and_then(|i| ks.get(i + 1)) == Some(&"channels") && bj["channels"] == jp(a.text())["channels"] && bj["channels"].len() == 3,
        &[&a, &b],
    );
    // ---------- kit channel say|reply|show: talk in a channel, its lead answers, patrol chases what no one answered (kit 0.31.8, kit api 1.44) ----------
    ok(t, kc, &["channel", "set", "herdr", "--lead", "boss"]);
    let o1 = oj(t, kc, &["channel", "list", "--json"]);
    let has_l = |t: &Ctx, l: &str| t.read(&occ).lines().any(|x| x == l);
    t.check(
        "channel set --lead alone: only the lead= line changes (repos, members kept); list --json: lead (set, else the first member, else the supervisor)",
        has_l(t, "channel.herdr.lead=boss") && has_l(t, "channel.herdr.repos=herdr-jay") && picks(&jp(o1.text())["channels"], &["name", "lead"]) == jp(r#"[["herdr","boss"],["other","boss"],["qt-app","t7f"]]"#),
        &[&o1],
    );
    // (#742) set with only --repo: the members kept (they were cleared); only --agent: the repos kept
    ok(t, kc, &["channel", "set", "herdr", "--repo", "herdr-x"]);
    let a1 = has_l(t, "channel.herdr.agents=dev") && has_l(t, "channel.herdr.repos=herdr-x");
    ok(t, kc, &["channel", "set", "herdr", "--agent", "dev"]);
    let a2 = has_l(t, "channel.herdr.repos=herdr-x");
    ok(t, kc, &["channel", "set", "herdr", "--repo", "herdr-jay"]);
    t.check(
        "channel set --repo alone: the members kept; --agent alone: the repos kept",
        a1 && a2 && has_l(t, "channel.herdr.agents=dev") && has_l(t, "channel.herdr.repos=herdr-jay") && has_l(t, "channel.herdr.lead=boss"),
        &[&t.read(&occ)],
    );
    ok(t, kc, &["channel", "join", "herdr", "--agent", "t16q"]);
    t.check("channel join: the lead kept", has_l(t, "channel.herdr.lead=boss"), &[&t.read(&occ)]);
    t.w(&chc.join("tabs/t9/tab.tsv"), "agent\tt7f\n");
    t.w(&chc.join("tabs/t3/tab.tsv"), "agent\tdev\n");
    let cl = chc.join("notes/channels");
    let qa = cl.join("qt-app.tsv");
    t.w(&lg, "");
    let o1 = ojh(t, kc, &fhc, &["channel", "say", "qt-app", "登入頁要用指紋嗎？", "--json"]);
    let o2 = k2(t, kc, Some(&fhc), &["channel", "say", "herdr", "誰管 herdr？", "--json"]);
    let (j2, e2) = (jp(&o2.out), o2.err.clone());
    let log = cat(t, &lg);
    t.check(
        "channel say: kept in the channel's log (you: no agent, no tab), sent to the lead's tab with how to reply; a lead with no tab: kept, sent false, a warning",
        jp(o1.text()) == jp(r#"{"channel":"qt-app","id":1,"lead":"t7f","sent":true,"delivered":{"to":"t7f","tab":"t9","state":"sent"}}"#)
            && flines(&qa).first().map(|x| x.split_once('\t').map_or("", |y| y.1).to_string()).unwrap_or_default() == "say\t\t\t登入頁要用指紋嗎？\t"
            && log.lines().any(|x| x == "send --json --queue --key chan:qt-app:1 t9 [#qt-app] 使用者 問：登入頁要用指紋嗎？（回：kit channel reply qt-app 1 '…'）")
            && j2["delivered"]["state"].s() == "failed"
            && without(&j2, "delivered") == jp(r#"{"channel":"herdr","id":1,"lead":"boss","sent":false}"#)
            && e2.contains("沒有格子")
            && log.lines().count() == 1,
        &[&o1, &o2.out, &e2, &log],
    );
    t.w(&lg, "");
    t.env("KIT_TAB", "t9");
    let o1 = ojh(t, kc, &fhc, &["channel", "reply", "qt-app", "1", "要，先做 Android", "--json"]);
    t.env("KIT_TAB", "t3");
    okh(t, kc, &fhc, &["channel", "say", "qt-app", "dev 問：用哪個套件？"]);
    t.env("KIT_TAB", "t9");
    let o2 = ojh(t, kc, &fhc, &["channel", "reply", "qt-app", "3", "用 A", "--json"]);
    t.unenv("KIT_TAB");
    let o3 = oj(t, kc, &["channel", "show", "qt-app", "--json"]);
    let o4 = oj(t, kc, &["channel", "show", "qt-app", "--limit", "2"]);
    let d3 = jp(o3.text());
    let m = &d3["messages"];
    let log = cat(t, &lg);
    t.check(
        "channel reply: linked to the message (answered); you asked: not sent; an agent asked: told in its tab; show: newest last, --limit",
        jp(o1.text()) == jp(r#"{"channel":"qt-app","id":2,"reply_to":1,"tab":null,"sent":false}"#)
            && jp(o2.text()) == jp(r#"{"channel":"qt-app","id":4,"reply_to":3,"tab":"t3","sent":true}"#)
            && log.lines().any(|x| x == "send --json --queue --key chan:qt-app:4 t3 [#qt-app] t7f 回你的 #3：用 A")
            && d3["channel"].s() == "qt-app"
            && d3["lead"].s() == "t7f"
            && picks(m, &["id", "from", "reply_to", "answered"]) == jp(r#"[[1,null,null,true],[2,"t7f",1,false],[3,"dev",null,true],[4,"t7f",3,false]]"#)
            && m[1]["tab"].s() == "t9"
            && m[0].keys() == ["id", "from", "tab", "at", "text", "reply_to", "answered", "files", "delivered", "for"]
            && d3["lead_tab"].s() == "t9"
            && m[0]["for"].is_null()
            && m[0]["files"] == jp("[]")
            && o4.text() == "#qt-app　負責：t7f\n#3 dev（剛剛）：dev 問：用哪個套件？\n#4 t7f（剛剛，回 #3）：用 A",
        &[&o1, &o2, &o3, &o4, &log],
    );
    let e1 = oj(t, kc, &["channel", "reply", "qt-app", "9", "x", "--json"]);
    let e2 = oj(t, kc, &["channel", "reply", "qt-app", "x", "y", "--json"]);
    let r3 = ok(t, kc, &["channel", "say", "qt-app"]).rc;
    let r4 = ok(t, kc, &["channel", "say", "Bad", "x"]).rc;
    t.check(
        "channel reply to a message not there (not_found), an id not digits (usage); say with nothing, a bad name: refused, nothing written",
        e1.rc != 0
            && jp(e1.text())["error"]["code"].s() == "not_found"
            && e2.rc != 0
            && jp(e2.text())["error"]["code"].s() == "usage"
            && r3 != 0
            && r4 != 0
            && flines(&qa).iter().filter(|x| !x.contains("deliver")).count() == 4
            && !cl.join("Bad.tsv").exists(),
        &[&e1, &e2, &r3, &r4],
    );
    // ---------- (#575) channel.X.parent=: a sub-channel under its parent, for display and the channel's own messages only ----------
    let pd = ch.join("parent");
    let (pw, pcf) = (pd.join("w"), pd.join("conf"));
    mkd(&pw);
    let pof = pcf.join("office.conf");
    t.w(&pof, "boss=boss\n");
    let pc = At { cwd: &pw, conf: &pcf };
    ok(t, pc, &["channel", "set", "nook", "--agent", "natasha", "--lead", "natasha"]);
    ok(t, pc, &["channel", "set", "classroom", "--agent", "teacher"]);
    ok(t, pc, &["channel", "set", "library", "--agent", "lib"]);
    ok(t, pc, &["channel", "set", "gone", "--agent", "g"]);
    ok(t, pc, &["channel", "set", "gone", "--to", "library"]);
    let o1 = ok(t, pc, &["channel", "set", "classroom", "--parent", "nook"]);
    let pl = |t: &Ctx, c: &str| t.read(&pcf.join("notes/channels").join(format!("{c}.tsv")));
    t.check(
        "channel set --parent alone: only the parent= line added (members kept); a (通知) line in both channels' logs says who",
        o1.rc == 0
            && o1.text() == "#classroom 的上層設成 #nook"
            && t.read(&pof).lines().any(|l| l == "channel.classroom.parent=nook")
            && t.read(&pof).lines().any(|l| l == "channel.classroom.agents=teacher")
            && ["classroom", "nook"].iter().all(|c| pl(t, c).contains("（通知）kit channel set：#classroom 的上層設成 #nook（使用者 改的"))
            && !pl(t, "library").contains("parent"),
        &[&o1, &t.read(&pof)],
    );
    let bad = [
        oj(t, pc, &["channel", "set", "library", "--parent", "library", "--json"]),
        oj(t, pc, &["channel", "set", "library", "--parent", "classroom", "--json"]),
        oj(t, pc, &["channel", "set", "nook", "--parent", "library", "--json"]),
        oj(t, pc, &["channel", "set", "library", "--parent", "nope", "--json"]),
        oj(t, pc, &["channel", "set", "library", "--parent", "gone", "--json"]),
        oj(t, pc, &["channel", "set", "library", "--parent", "-", "--json"]),
        oj(t, pc, &["channel", "set", "library", "--parent", "nook", "--to", "nook", "--json"]),
    ];
    let codes: Vec<String> = bad.iter().map(|o| if o.rc == 0 { "ok".into() } else { jp(o.text())["error"]["code"].s().to_string() }).collect();
    ok(t, pc, &["channel", "set", "other", "--agent", "o", "--parent", "nook"]);
    let mt = oj(t, pc, &["channel", "set", "nook", "--to", "other", "--json"]);
    t.check(
        "channel set --parent refused: itself, a sub-channel (one level), a channel with sub-channels, none, merged away; - with none; with --to; nook (has subs) into a sub-channel",
        codes == ["usage", "usage", "usage", "not_found", "moved", "not_found", "usage"]
            && !t.read(&pof).contains("channel.library.parent")
            && !t.read(&pof).contains("channel.nook.parent")
            && t.read(&pof).lines().any(|l| l == "channel.other.parent=nook")
            && mt.rc != 0
            && !t.read(&pof).contains("channel.nook.to"),
        &[&codes.join(" "), &mt, &t.read(&pof)],
    );
    let lj = oj(t, pc, &["channel", "list", "--json"]);
    let lt = oj(t, pc, &["channel", "list"]);
    let sj = oj(t, pc, &["status", "--json"]);
    let c = jp(lj.text())["channels"].clone();
    let names: Vec<&str> = lt.text().lines().map(|l| l.trim_start_matches("　└ ").split('　').next().unwrap_or("")).collect();
    t.check(
        "channel list / status --json: parent only on a sub-channel; text: sub-channels indented right under their parent",
        sel(&c, |x| x["name"].s() == "classroom")[0]["parent"].s() == "nook"
            && sel(&c, |x| x["name"].s() == "nook")[0].keys() == ["name", "repos", "agents", "configured", "tasks", "lead", "lead_tab"]
            && jp(sj.text())["channels"] == c
            && names == ["#library", "#nook", "#classroom", "#other"]
            && lt.text().lines().nth(2).is_some_and(|l| l.starts_with("　└ #classroom")),
        &[&lj, &lt, &sj],
    );
    // (#599) kit channel order CH [--before CH2] / CH --member WHO [--before WHO2]: one moved, the whole order written back
    let before = t.read(&pof);
    let bad = [
        oj(t, pc, &["channel", "order", "nope", "--json"]),
        oj(t, pc, &["channel", "order", "nook", "--before", "nope", "--json"]),
        oj(t, pc, &["channel", "order", "gone", "--json"]),
        oj(t, pc, &["channel", "order", "Bad", "--json"]),
        oj(t, pc, &["channel", "order", "nope", "--member", "x1", "--json"]),
        oj(t, pc, &["channel", "order", "nook", "--before", "nook", "--json"]),
        oj(t, pc, &["channel", "order", "nook", "library", "--json"]),
        oj(t, pc, &["channel", "order", "nook", "--member", "x!", "--json"]),
    ];
    let codes: Vec<String> = bad.iter().map(|o| if o.rc == 0 { "ok".into() } else { jp(o.text())["error"]["code"].s().to_string() }).collect();
    t.check(
        "channel order refused: a channel kit does not know (or --before one), merged away, a bad name, before itself, two channels, a bad member; office.conf as it was",
        codes == ["not_found", "not_found", "moved", "usage", "not_found", "usage", "usage", "usage"] && t.read(&pof) == before,
        &[&codes.join(" "), &t.read(&pof)],
    );
    let o1 = ok(t, pc, &["channel", "order", "nook", "--before", "library"]);
    let o2 = ok(t, pc, &["channel", "order", "classroom"]);
    ok(t, pc, &["channel", "order", "nook", "--member", "x1"]);
    let o3 = oj(t, pc, &["channel", "order", "nook", "--member", "x1", "--before", "natasha", "--json"]);
    let lj = oj(t, pc, &["channel", "list", "--json"]);
    let lt = oj(t, pc, &["channel", "list"]);
    let sj = oj(t, pc, &["status", "--json"]);
    let c = jp(lj.text())["channels"].clone();
    let jn: Vec<String> = c.arr().iter().map(|x| x["name"].s().to_string()).collect();
    let names: Vec<&str> = lt.text().lines().map(|l| l.trim_start_matches("　└ ").split('　').next().unwrap_or("")).collect();
    t.check(
        "channel order: before another, else last; the whole order in one channel.order= line, a member's in channel.nook.order=; list --json / status --json in that order, order only on nook; text: sub-channels under their parent",
        o1.text() == "頻道順序：#classroom、#nook、#library、#other"
            && o2.text() == "頻道順序：#nook、#library、#other、#classroom"
            && jp(o3.text()) == jr(r#"{"name":"nook","order":["x1","natasha"]}"#, &[])
            && t.read(&pof).lines().filter(|l| l.contains("order=")).collect::<Vec<_>>() == ["channel.order=nook,library,other,classroom", "channel.nook.order=x1,natasha"]
            && jn == ["nook", "library", "other", "classroom"]
            && sel(&c, |x| x["name"].s() == "nook")[0]["order"] == jr(r#"["x1","natasha"]"#, &[])
            && sel(&c, |x| x["name"].s() == "library")[0].keys() == ["name", "repos", "agents", "configured", "tasks", "lead", "lead_tab"]
            && jp(sj.text())["channels"] == c
            && names == ["#nook", "#other", "#classroom", "#library"],
        &[&o1, &o2, &o3, &lj, &lt, &sj, &t.read(&pof)],
    );
    t.w(&pof, &t.read(&pof).lines().filter(|l| !l.contains("order=")).map(|l| format!("{l}\n")).collect::<String>());
    // borrowed lead: no lead= (or one with no open tab): the parent's lead= takes it, said so; the members never read parent
    t.w(&pcf.join("tabs/t20/tab.tsv"), "agent\tnatasha\n");
    t.w(&lg, "");
    let s1 = ojh(t, pc, &fhc, &["channel", "say", "classroom", "教材放哪？", "--json"]);
    ok(t, pc, &["channel", "set", "classroom", "--lead", "teacher"]);
    let s2 = ojh(t, pc, &fhc, &["channel", "say", "classroom", "第二題？", "--json"]);
    t.w(&pcf.join("tabs/t21/tab.tsv"), "agent\tteacher\n");
    let s3 = ojh(t, pc, &fhc, &["channel", "say", "classroom", "第三題？", "--json"]);
    let log = cat(t, &lg);
    t.check(
        "channel say on a sub-channel: no lead= or its lead not open: the parent's lead gets it, (經 #nook …) in it and a line kept; its own open lead: as before",
        jp(s1.text())["lead"].s() == "natasha"
            && jp(s2.text())["lead"].s() == "natasha"
            && jp(s3.text())["lead"].s() == "teacher"
            && log.lines().any(|l| l == "send --json --queue --key chan:classroom:2 t20 [#classroom] （經 #nook 的負責人代收，parent）使用者 問：教材放哪？（回：kit channel reply classroom 2 '…'）")
            && !log.lines().any(|l| l.contains(" t21 ") && l.contains("經 #nook"))
            && pl(t, "classroom").contains("（通知）訊息 #2 經 #nook 的負責人 natasha 代收（parent）"),
        &[&s1, &s2, &s3, &log],
    );
    // a private card on the sub-channel: its words go to its own people, never to the parent's lead
    t.w(&lg, "");
    let pv = oj(t, pc, &["task", "new", "私事", "--private", "--channel", "classroom", "--json"]);
    let pn = jp(pv.text())["id"].clone();
    let pn = if pn.is_null() { "1".to_string() } else { pn.to_string().trim_matches('"').to_string() };
    okh(t, pc, &fhc, &["task", "say", &pn, "只給這張卡的人"]);
    let log = cat(t, &lg);
    t.check("a private card on a sub-channel: nothing sent to the parent's lead", !log.lines().any(|l| l.contains(" t20 ")), &[&pv, &log]);
    let o9 = ok(t, pc, &["channel", "set", "classroom", "--parent", "-"]);
    t.check(
        "channel set --parent -: the line out, said in both logs",
        o9.text() == "#classroom 不再是 #nook 的子頻道" && !t.read(&pof).contains("channel.classroom.parent") && pl(t, "nook").contains("#classroom 不再是 #nook 的子頻道"),
        &[&o9],
    );
    okh(t, kc, &fhc, &["channel", "say", "qt-app", "沒人回的"]);
    let co = now() - 10800;
    let cos = co.to_string();
    let back = |t: &Ctx| {
        for e in std::fs::read_dir(&cl).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with(".tsv") {
                remap(t, &e.path(), |c| c[0] = cos.clone());
            }
        }
    };
    back(t);
    let p = oj(t, kc, &["office", "patrol", "--json"]);
    let p2 = oj(t, kc, &["office", "patrol"]);
    let cc = [("@O@", cos.as_str())];
    t.check(
        "office patrol: a channel question no reply for the idle window: why channel (id null, channel, msg, lead); answered ones not",
        sel(&jp(p.text())["stuck"], |x| x["why"].s() == "channel")
            == jr(r#"[{"id":null,"why":"channel","since":@O@000,"text":"誰管 herdr？","channel":"herdr","msg":1,"lead":"boss","nudged":0,"escalated":false},{"id":null,"why":"channel","since":@O@000,"text":"沒人回的","channel":"qt-app","msg":5,"lead":"t7f","nudged":0,"escalated":false}]"#, &cc)
            && p2.lines().any(|x| x == "#qt-app 的問題 #5 還沒回（3 小時前起，負責 t7f）：沒人回的"),
        &[&p, &p2],
    );
    t.w(&lg, "");
    okh(t, kc, &fhc, &["office", "patrol", "--nudge"]);
    let o1 = cat(t, &lg);
    t.w(&lg, "");
    okh(t, kc, &fhc, &["office", "patrol", "--nudge"]);
    let sh = oj(t, kc, &["channel", "show", "qt-app", "--json"]);
    t.check(
        "office patrol --nudge: the lead told (a nudge line, not a message); not again within the window",
        o1.lines().any(|x| x == "send --json --queue --key chan:qt-app:5 --ttl 7200 t9 巡邏：#qt-app 的問題還沒回：沒人回的（回：kit channel reply qt-app 5 '…'）")
            && cut(&last(&qa), &[2, 6]) == "nudge\t5"
            && cut(&last(&cl.join("herdr.tsv")), &[2, 6]) == "nudge\t1"
            && t.read(&lg).is_empty()
            && jp(sh.text())["messages"].len() == 5,
        &[&o1, &sh],
    );
    app(t, &qa, &format!("{co}\tnudge\t\t\t巡邏：\t5\n"));
    remap(t, &qa, |c| c[0] = cos.clone());
    let p = oj(t, kc, &["office", "patrol", "--json"]);
    okh(t, kc, &fhc, &["office", "patrol", "--nudge"]);
    t.check(
        "office patrol: a channel question nudged twice: escalated; --nudge: to the supervisor",
        picks(&sel(&jp(p.text())["stuck"], |x| num(&x["msg"], 5)), &["nudged", "escalated"]) == jp("[[2,true]]") && cut(&last(&qa), &[5]) == "巡邏：#qt-app 的問題 #5 提醒 t7f 2 次都沒動（沒人回的），請改派或決定",
        &[&p],
    );
    t.w(&lg, "");
    t.env("KIT_TAB", "t9");
    let o = ojh(t, kc, &fhc, &["task", "new", "做指紋登入", "--channel", "qt-app", "--from-msg", "5", "--json"]);
    t.unenv("KIT_TAB");
    let e1 = ok(t, kc, &["task", "new", "x", "--from-msg", "1"]);
    let j = jp(o.text());
    let n = j["id"].n();
    let p = oj(t, kc, &["office", "patrol", "--json"]);
    t.check(
        "task new --channel --from-msg: the message quoted first, the channel says 開成任務 #N (answered, patrol stops); --from-msg without --channel: usage",
        picks(&j["thread"], &["kind", "text"]) == jp(r#"[["new","做指紋登入"],["reply","「沒人回的」（#qt-app 的訊息 #5，使用者 說的）"]]"#)
            && last(&qa).split_once('\t').map(|x| x.1.to_string()) == Some(format!("reply\tt7f\tt9\t開成任務 #{n}\t5"))
            && jp(p.text()).ok()
            && sel(&jp(p.text())["stuck"], |x| num(&x["msg"], 5)) == jp("[]")
            && e1.rc != 0
            && e1.has("--from-msg"),
        &[&o, &e1, &p],
    );
    // (#693) a question that names its card: answered by another cell's words on that card; not by the asker's own, nor when a person asked
    let nf = chc.join(format!("notes/tasks/{n}.tsv"));
    let (qa0, nf0) = (t.read(&qa), t.read(&nf));
    app(t, &qa, &format!("{co}\tsay\tqa\tt8\t[#qt-app #{n}] 請各格回一句\t\n{co}\tsay\t\t\t[#qt-app #{n}] 請回我\t\n"));
    let left = |t: &mut Ctx, who: &str| {
        t.w(&nf, nf0.lines().filter(|l| !l.contains("\treply\t")).map(|l| format!("{l}\n")).collect::<String>() + who);
        let p = oj(t, kc, &["office", "patrol", "--json"]);
        sel(&jp(p.text())["stuck"], |x| x["text"].s().starts_with(&format!("[#qt-app #{n}]"))).to_string()
    };
    let later = co + 60;
    let own = left(t, &format!("{later}\treply\tqa\tt8\t補一句\t\n"));
    let other = left(t, &format!("{later}\treply\tdev\tt9\t沒有\t\n"));
    let sent = left(t, &format!("{later}\thc\tqa\tt8\t沒有\tt9\n"));
    let before = left(t, &format!("{}\treply\tdev\tt9\t早就說的\t\n", co - 60));
    let two = |x: &str| x.contains("請各格回一句") && x.contains("請回我");
    let one = |x: &str| !x.contains("請各格回一句") && x.contains("請回我");
    t.check(
        "office patrol: a cell's channel question naming its card is answered by another cell's words on the card since (#693)",
        two(&own) && two(&before) && one(&other) && one(&sent),
        &[&own, &before, &other, &sent],
    );
    t.w(&qa, &qa0);
    t.w(&nf, &nf0);
    let fhp = of.join("fakehcp");
    fake(t, &fhp, FHP);
    let lp = fhp.join("log");
    t.w(&cw.join("design.html"), "<h1>稿</h1>\n");
    t.env("KIT_TAB", "t3");
    let o = ojh(t, kc, &fhp, &["channel", "say", "qt-app", "設計稿看一下", "--file", "design.html", "--json"]);
    t.unenv("KIT_TAB");
    let e1 = ok(t, kc, &["channel", "say", "qt-app", "x", "--file", "nope.png"]);
    let j = jp(o.text());
    let n = j["id"].n();
    let o2 = oj(t, kc, &["channel", "show", "qt-app", "--json"]);
    let ms = jp(o2.text())["messages"].clone();
    let dh = cw.join("design.html").to_string_lossy().into_owned();
    let log = cat(t, &lp);
    t.check(
        "channel say --file: each member (the lead too, not itself) gets it over hc put, the sentence says where it landed; kept with its path; show --json files; a file not there: not_found",
        j["sent"] == J::Bool(true)
            && j["lead"].s() == "t7f"
            && log.split_once('\n').is_some_and(|(l, r)| {
                // (a copy in a folder of kit's own, another name each time)
                l.starts_with("put t9 /") && l.contains("/ctx/put.") && l.ends_with("/design.html") && r == format!("send --json --queue --key chan:qt-app:{n} t9 [#qt-app] dev 問：設計稿看一下（附檔：/in/t9/design.html）（回：kit channel reply qt-app {n} '…'）")
            })
            && ms[ms.len().wrapping_sub(1)]["files"] == J::Arr(vec![J::Obj(vec![("name".into(), J::Str("design.html".into())), ("path".into(), J::Str(dh.clone()))])])
            && e1.rc != 0
            && e1.has("nope.png"),
        &[&o, &log, &o2, &e1],
    );
    // ---------- patrol: your question on a card not answered for ten minutes (not the idle window: you wait for it) (kit 0.31.9, kit api 1.45) ----------
    let u = tsvs(&td).into_iter().max().unwrap_or(0) + 1;
    let us = u.to_string();
    let m = now() - 1200;
    let fu = f(&us);
    t.w(&fu, format!("{m}\tnew\t\t\t問的卡\toffice\n{m}\ttake\tdev\tt7\t\t\n{m}\treply\t\t\t這個?\tdev\n"));
    let age = |t: &Ctx| remap(t, &fu, |c| c[0] = (c[0].parse::<i64>().unwrap_or(0) - 900).to_string());
    let tag = format!("#{u}]");
    let mine = |t: &Ctx| cat(t, &lg).lines().filter(|x| x.contains(&tag)).collect::<Vec<_>>().join("\n");
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let o1 = mine(t);
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let o2 = mine(t);
    age(t);
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    age(t);
    t.w(&lg, "");
    okh(t, at, &fhc, &["office", "patrol", "--nudge"]);
    let o3 = mine(t);
    let ms = m.to_string();
    let uu = [("@U@", us.as_str()), ("@M@", ms.as_str())];
    t.check(
        "office patrol: your question not answered 10 minutes: why user; --nudge: to whom it went, not again within 10 minutes, nudged twice: to the supervisor",
        sel(&jp(p.text())["stuck"], id_is(u as i64)) == jr(r#"[{"id":@U@,"why":"user","since":@M@000,"text":"這個?","nudged":0,"escalated":false}]"#, &uu)
            && rxl(&o1, &format!("send --json --queue --key task:{u}:patrol --ttl {{n}} t7 [#office #{u}] 巡邏：站長問的話還沒回，現在卡在哪？"))
            && o2.is_empty()
            && rxl(&o3, &format!("send --json --queue --key task:{u}:patrol --ttl {{n}} t3 [#office #{u}] 巡邏：#{u} 提醒 dev 2 次都沒動（站長問的話還沒回：這個?），請改派或決定")),
        &[&p, &o1, &o2, &o3],
    );
    t.env("HC_TERMINAL_ID", "t7");
    ok(t, at, &["task", "say", &us, "--kind", "reply", "回了"]);
    t.unenv("HC_TERMINAL_ID");
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check("office patrol: answered (a word from the taker): not listed", jp(p.text()).ok() && sel(&jp(p.text())["stuck"], id_is(u as i64)) == jp("[]"), &[&p]);
    // ---------- office report: the supervisor's morning report kept in kit; office say --tab: the tab it was said from on the card (kit 0.32.0, kit api 1.46) ----------
    let nomx = |o: &Out| o.lines().filter(|x| !x.starts_with("昨天的指標")).collect::<Vec<_>>().join("\n").trim_end_matches('\n').to_string(); // (yesterday's metrics: kit office metrics' part)
    let o1 = nomx(&ok(t, at, &["office", "report"]));
    let o2 = oj(t, at, &["office", "report", "--json"]);
    let rep = of.join("rep.txt");
    t.w(&rep, "早報\n\n昨天做完 3 件  \n");
    let rp = rep.to_string_lossy().into_owned();
    t.env("HC_TERMINAL_ID", "t3");
    let o3 = ok(t, at, &["office", "report", "--file", &rp]);
    t.unenv("HC_TERMINAL_ID");
    let o4 = oj(t, at, &["office", "report", "--json"]);
    let o5 = nomx(&oj(t, at, &["office", "report"]));
    let o6 = ok(t, at, &["office", "report", "x", "--file", &rp]);
    let xx = "x".repeat(16001);
    let o7 = ok(t, at, &["office", "report", &xx]);
    let o8 = oj(t, at, &["office", "report", "今天的", "--json"]);
    let j2 = jp(o2.text());
    let mx = &j2["metrics"];
    let (j4, j8) = (jp(o4.text()), jp(o8.text()));
    t.check(
        "office report: none yet; --file kept (the tab and its agent, trailing spaces trimmed); read back as text and JSON; words; both, too long: refused",
        o1 == "（還沒有早報）"
            && (mx.is_null() || mx.s().starts_with("昨天的指標"))
            && j2["dropped"] == jp("[]")
            && without(&without(&j2, "metrics"), "dropped") == jp(r#"{"at":null,"agent":null,"tab":null,"text":null,"commits":[],"split":null}"#)
            && o3.text() == "早報記下了（kit office report 看）"
            && j4["text"].s() == "早報\n\n昨天做完 3 件"
            && j4["agent"].s() == "boss"
            && j4["tab"].s() == "t3"
            && matches!(j4["at"], J::Num(x) if x > 1e12)
            && o5.split_once('\n').map(|x| x.1) == Some("早報\n\n昨天做完 3 件")
            && o5.lines().next() == Some("早報（剛剛，boss t3）")
            && o6.rc != 0
            && o7.rc != 0
            && o7.has("太長")
            && j8["text"].s() == "今天的"
            && j8["agent"].is_null(),
        &[&o1, &o2, &o3, &o4, &o5, &o6, &o8],
    );
    let o1 = oj(t, at, &["office", "say", "--tab", "t7", "這格的事開成任務", "--json"]);
    let u = jp(o1.text())["id"].n().to_string();
    let o2 = oj(t, at, &["task", "show", &u, "--json"]);
    let o3 = ok(t, at, &["office", "say", "--tab", "a b", "x"]);
    let c = jp(o2.text());
    t.check(
        "office say --tab: from in its JSON; a from line, the tab and its agent in the card's tabs and agents, the state still new; a bad tab: usage",
        jp(o1.text())["from"].s() == "t7"
            && flines(&f(&u)).iter().any(|x| x.ends_with("\tfrom\tdev\tt7\t\t"))
            && c["tabs"] == jp(r#"["t7"]"#)
            && c["agents"] == jp(r#"["dev"]"#)
            && c["state"].s() == "new"
            && o3.rc != 0
            && o3.has("格子只能是"),
        &[&o1, &o2, &o3],
    );
    // ---------- your channel question: delivered or not kept (to the supervisor at once when the lead did not get it); this tab's stopcheck lists it until answered; the patrol: 10 minutes for yours (kit 0.32.0, kit api 1.46) ----------
    let dc = of.join("deliver");
    let (dw, dcc, dh) = (dc.join("w"), dc.join("conf"), dc.join("hc"));
    mkd(&dw);
    t.git(&dw, &["init", "-q"]);
    t.w(&dcc.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&dcc.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    t.w(&dcc.join("office.conf"), "channel.qt.lead=dev\nchannel.qt2.lead=nobody\nchannel.qt3.lead=dev\n");
    fake(t, &dh, FDC);
    let dl = dh.join("log");
    let dk = At { cwd: &dw, conf: &dcc };
    let o1 = ojh(t, dk, &dh, &["channel", "say", "qt", "所以可以模擬下單了?", "--json"]);
    let o2 = ojh(t, dk, &dh, &["channel", "say", "qt2", "沒人管的?"]);
    let o3 = ojh(t, dk, &dh, &["channel", "say", "qt2", "再問", "--json"]);
    let o4 = ojh(t, dk, &dh, &["channel", "show", "qt", "--json"]);
    t.env("HC_TERMINAL_ID", "t7");
    let o5 = ojh(t, dk, &dh, &["task", "stopcheck"]);
    t.env("HC_TERMINAL_ID", "t3");
    let o6 = ojh(t, dk, &dh, &["task", "stopcheck", "--json"]);
    t.unenv("HC_TERMINAL_ID");
    let j3 = jp(o3.text());
    let log = cat(t, &dl);
    t.check(
        "channel say from you: delivered kept (the lead busy: queued); the lead has no tab: to the supervisor at once; show --json: delivered",
        jp(o1.text())["delivered"] == jp(r#"{"to":"dev","tab":"t7","state":"queued"}"#)
            && o2.text() == "記在 #qt2（訊息 #1），負責的是 nobody，沒送到，改送主管 boss（t3）"
            && j3["sent"] == J::Bool(false)
            && j3["delivered"] == jp(r#"{"to":"boss","tab":"t3","state":"sent"}"#)
            && log.lines().any(|x| x.starts_with("send --json --queue --key chan:qt2:1 t3 [#qt2] 站長問：沒人管的?（負責的 nobody 沒收到"))
            && jp(o4.text())["messages"][0]["delivered"]["state"].s() == "queued",
        &[&o1, &o2, &o3, &o4, &log],
    );
    t.check(
        "task stopcheck: your channel questions sent to this tab, not answered yet",
        o5.text() == "頻道 #qt 站長問的還沒回（訊息 #1）：所以可以模擬下單了?（回：kit channel reply qt 1 '…'）" && picks(&jp(o6.text())["left"], &["kind", "channel", "msg"]) == jp(r#"[["chan","qt2",1],["chan","qt2",2]]"#),
        &[&o5, &o6],
    );
    t.env("HC_TERMINAL_ID", "t7");
    okh(t, dk, &dh, &["channel", "reply", "qt", "1", "可以了"]);
    let o1 = ojh(t, dk, &dh, &["task", "stopcheck"]);
    t.unenv("HC_TERMINAL_ID");
    let o2 = ojh(t, dk, &dh, &["channel", "show", "qt", "--json"]);
    t.check("channel reply: off this tab's stopcheck; delivered answered", o1.text().is_empty() && jp(o2.text())["messages"][0]["delivered"]["state"].s() == "answered", &[&o1, &o2]);
    let u = jp(ojh(t, dk, &dh, &["task", "new", "卡上問", "--json"]).text())["id"].n();
    let us = u.to_string();
    t.env("HC_TERMINAL_ID", "t7");
    okh(t, dk, &dh, &["task", "take", &us]);
    t.unenv("HC_TERMINAL_ID");
    okh(t, dk, &dh, &["task", "say", &us, "這個好了嗎"]);
    t.env("HC_TERMINAL_ID", "t7");
    let o1 = ojh(t, dk, &dh, &["task", "stopcheck", "--json"]);
    let o2 = ojh(t, dk, &dh, &["task", "stopcheck", "--hook"]);
    okh(t, dk, &dh, &["task", "say", &us, "--kind", "reply", "好了"]);
    let o3 = ojh(t, dk, &dh, &["task", "stopcheck"]);
    t.unenv("HC_TERMINAL_ID");
    let j2 = jp(o2.text());
    t.check(
        "task stopcheck: your words on its card not answered yet (the Stop hook blocks); answered: off",
        jp(o1.text())["left"] == jr(r#"[{"id":@U@,"kind":"user","text":"這個好了嗎"}]"#, &[("@U@", &us)]) && j2["decision"].s() == "block" && j2["reason"].s().contains("站長問的話還沒回") && o3.text().is_empty(),
        &[&o1, &o2, &o3],
    );
    let v = jp(ojh(t, dk, &dh, &["task", "new", "沒人接", "--json"]).text())["id"].n();
    app(t, &dcc.join("office.conf"), "boss=lead\n");
    t.w(&dcc.join("tabs/t3/tab.tsv"), "agent\tlead\n");
    let o1 = ojh(t, dk, &dh, &["task", "say", &v.to_string(), "--to", "ghost", "有人嗎"]);
    t.check(
        "task say from you: not delivered: to the supervisor at once, a notice on the card",
        o1.text() == format!("記在任務 #{v} 了，沒送到 ghost（它沒有格子），改送主管 lead") && flines(&dcc.join(format!("notes/tasks/{v}.tsv"))).iter().any(|x| x.contains("\tnotice\t\t\t沒送到 ghost，改送主管 lead（t3）\tlead") && x.ends_with("\tlead")),
        &[&o1],
    );
    let m = now() - 700;
    app(t, &dcc.join("notes/channels/qt3.tsv"), &format!("{m}\tsay\t\t\t十一分鐘前問的\t\n{m}\tsay\tdev\tt7\t agent 問的\t\n"));
    // (#365 action 4) an agent's words a day old: what asks no one is told only, never a question left; what asks is
    let old = now() - 86400;
    app(t, &dcc.join("notes/channels/qt4.tsv"), &format!("{old}\tsay\tdev\tt7\t突變測試先停，其他照常\t\n{old}\tsay\tdev\tt7\t（通知，不用回）分工改了？看規則\t\n{old}\tsay\tdev\tt7\t誰管這台\t\n"));
    let o1 = ojh(t, dk, &dh, &["office", "patrol", "--json"]);
    t.check(
        "office patrol: your channel question after 10 minutes (not --idle); an agent's: --idle",
        picks(&sel(&jp(o1.text())["stuck"], |x| x["why"].s() == "channel" && x["channel"].s() == "qt3"), &["msg"]) == jp("[[1]]"),
        &[&o1],
    );
    t.check(
        "office patrol: an agent's channel words that ask no one, or begin （通知: not stuck; a question: is",
        picks(&sel(&jp(o1.text())["stuck"], |x| x["why"].s() == "channel" && x["channel"].s() == "qt4"), &["msg"]) == jp("[[3]]"),
        &[&o1],
    );
    t.w(&dl, "");
    t.env("HC_TERMINAL_ID", "t3");
    ojh(t, dk, &dh, &["channel", "say", "qt", "站長說先做 A", "--for", "t9", "--json"]);
    t.unenv("HC_TERMINAL_ID");
    let o2 = ojh(t, dk, &dh, &["channel", "show", "qt", "--json"]);
    let o3 = ojh(t, dk, &dh, &["channel", "list", "--json"]);
    let e1 = ojh(t, dk, &dh, &["channel", "say", "qt", "x", "--for", "a b", "--json"]);
    let o4 = ojh(t, dk, &dh, &["channel", "show", "qt"]);
    let d2 = jp(o2.text());
    let ms = d2["messages"].arr();
    let ml = ms.last().cloned().unwrap_or(J::Bad);
    let log = cat(t, &dl);
    t.check(
        "channel say --for: passed on for another tab (kept, show --json for, the lead told who said it); show/list --json: lead_tab (the lead's tab as kit finds it, none: null); a bad --for: usage",
        d2["lead_tab"].s() == "t7"
            && picks(&J::Arr(vec![ml]), &["from", "for", "text"]) == jp(r#"[["lead","t9","站長說先做 A"]]"#)
            && d2["messages"][0]["for"].is_null()
            && log.lines().any(|x| x.starts_with("send ") && x[5..].contains(" t7 [#qt] lead（代 t9） 問：站長說先做 A"))
            && picks(&jp(o3.text())["channels"], &["name", "lead_tab"]) == jp(r#"[["qt","t7"],["qt2",null],["qt3","t7"],["w","t3"]]"#)
            && o4.lines().any(|x| x.strip_prefix('#').is_some_and(|y| y.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(" lead（代 t9）")))
            && e1.rc != 0
            && jp(e1.text())["error"]["code"].s() == "usage",
        &[&o2, &o3, &o4, &e1, &log],
    );
    // ---------- kit office metrics: does the office keep its card rules, day by day; under target 2 days: an action on improve_task=; at target 3 days: 達標 (kit 0.32.3, kit api 1.52) ----------
    let md = tt.join("mx");
    let (mw, mc, mh) = (md.join("w"), md.join("conf"), md.join("hc"));
    mkd(&mw);
    mkd(&mc.join("notes/tasks"));
    t.git(&mw, &["init", "-q"]);
    t.w(&mc.join("tabs/t2/tab.tsv"), "agent\tdev\n");
    t.w(&mc.join("tabs/t4/tab.tsv"), "agent\tops\n");
    t.w(&mc.join("office.conf"), "machine=mac\nchannel.app.repos=app\nchannel.app.agents=dev,far/t2,gone/t5\nimprove_task=1\nimprove_agent=boss\n");
    let (mb, y) = midnight();
    let day = |k: i64| kit_rs::sh::date_at(mb - k * 86400 + 43200, "+%Y-%m-%d").unwrap_or_default().trim().to_string();
    let (d0, d1, d2, d3) = (day(1), day(2), day(3), day(4));
    let a = t.home().join("src/app");
    mkd(&a);
    t.git(&a, &["init", "-q"]);
    t.git(&a, &["config", "user.email", "t@t"]);
    t.git(&a, &["config", "user.name", "t"]);
    let yd = format!("{y} +0000");
    t.env("GIT_AUTHOR_DATE", &yd);
    t.env("GIT_COMMITTER_DATE", &yd);
    for msg in ["a\n\nTask: 2\nHerdr: mac/t2", "b\n\nHerdr: mac/t4", "c"] {
        t.git(&a, &["commit", "-q", "--allow-empty", "-m", msg]);
    }
    t.unenv("GIT_AUTHOR_DATE");
    t.unenv("GIT_COMMITTER_DATE");
    t.git(&a, &["commit", "-q", "--allow-empty", "-m", "today, not counted"]);
    let s1 = t.git(&a, &["rev-parse", "HEAD~3"]);
    let tm = mc.join("notes/tasks");
    let o = y - 5 * 86400;
    t.w(&tm.join("1.tsv"), format!("{o}\tnew\t\t\t改善規矩\toffice\n"));
    t.w(&tm.join("2.tsv"), format!("{y}\tnew\tdev\tt2\t做 A\tapp\n{}\treply\tdev\tt2\t我先做畫面\t\n{}\tact\tdev\tt2\t等 CI 綠\t|dev\n{}\tact\tdev\tt2\t等審查\t|dev\n{}\twait\tdev\tt2\tci:abc\t2|\n", y + 60, y + 90, y + 95, y + 96));
    t.w(&tm.join("3.tsv"), format!("{o}\tnew\t\t\t做 B\tapp\n{y}\ttake\tops\tt4\t\t\n{}\tnotice\t\t\t事件：ci abc1234 紅（app）\t\n{}\treply\tops\tt4\t我看一下\t\n", y + 10, y + 20));
    t.w(&tm.join("4.tsv"), format!("{y}\tnew\t\t\tCI 紅：app\tapp\n{y}\tset\t\t\tci:abc5678\tevent\n{y}\treply\t\t\tci abc5678 紅\t\n{y}\tact\t\t\t看 CI 為什麼紅\t|boss\n"));
    t.w(&tm.join("5.tsv"), format!("{y}\tnew\tdev\tt2\t做完的\tapp\n{}\tfyi\tdev\tt2\t照舊做\t\n{}\tdone\tdev\tt2\t下次\t\n", y + 20, y + 30));
    t.w(&mc.join("office-sends.tsv"), format!("{y}\tt2\town\n{y}\tt2\town\n{y}\tt2\tdeny\n{y}\tt4\tauto\n{y}\tt4\tdeny\n{}\tt2\tdeny\n{}\tt4\tdeny\n", mb + 10, mb - 2 * 86400));
    let om = mc.join("office-metrics.tsv");
    t.w(&om, format!("{d1}\tsend\t1\t4\t25\tt2×3\n{d1}\tsplit\t2\t2\t100\t\n{d2}\tsplit\t3\t3\t100\t\n{d1}\tflow\t1\t2\t50\t#9×1\n{d3}\tsplit\t1\t2\t50\tt9×1\n"));
    let sf = "f".repeat(64);
    fake(t, &mh, &FMX.replace("@S1@", &s1).replace("@SF@", &sf));
    let mk = At { cwd: &mw, conf: &mc };
    let m1 = ojh(t, mk, &mh, &["office", "metrics"]);
    let m2 = ojh(t, mk, &mh, &["office", "metrics", "--json"]);
    let c1: Vec<String> = flines(&tm.join("1.tsv")).iter().map(|x| x.split_once('\t').map_or(String::new(), |y| y.1.to_string())).collect();
    let n1 = flines(&om).len();
    let m3 = ojh(t, mk, &mh, &["office", "metrics", "--raw"]);
    let m4 = ojh(t, mk, &mh, &["office", "report"]);
    let m5 = ojh(t, mk, &mh, &["office", "report", "--json"]);
    let r1 = okh(t, mk, &mh, &["office", "metrics", "--days", "0"]).rc;
    let r2 = okh(t, mk, &mh, &["office", "metrics", "extra"]).rc;
    let rows = flines(&om).into_iter().filter(|x| x.starts_with(&format!("{d0}\t"))).collect::<Vec<_>>().join("\n");
    let want = [
        "commit\t1\t4\t25\tmac/t4×1,far/t2×1",
        "send\t5\t9\t55\tt4×2,t2×1,far/t2×1",
        "split\t3\t3\t100\t",
        "flow\t2\t4\t50\t#4×1,#3×1",
        "wait\t1\t2\t50\tdev×1",
        "ci\t1\t2\t50\t#4×1",
        "commit@mac\t1\t3\t33\tmac/t4×1",
        "send@mac\t2\t5\t40\tt4×2,t2×1",
        "commit@far\t1\t2\t50\tfar/t2×1",
        "send@far\t3\t4\t75\tfar/t2×1",
        "commit@gone\t-\t-\t-\t沒量到",
        "send@gone\t-\t-\t-\t沒量到",
    ]
    .iter()
    .map(|x| format!("{d0}\t{x}"))
    .collect::<Vec<_>>()
    .join("\n");
    t.check(
        "office metrics: yesterday's rows (commits deduped across machines, a machine not reached: 沒量到, bad remote lines dropped; the misses by who)",
        m1.rc == 0 && rows == want,
        &[&rows, &want, &m1],
    );
    let t1 = flines(&tm.join("1.tsv")).iter().skip(1).map(|x| cut(x, &[2, 3, 4, 5, 6])).collect::<Vec<_>>().join("\n");
    t.check(
        "office metrics: under target 2 days measured: an action on improve_task= for improve_agent= (the misses named); at target 3 days after one under: 達標 once",
        t1 == "act\t\t\thc send 自己標卡 只有 55%（目標 90%），主要是 t4×2、t2×1、far/t2×1：補機制\t|boss\nnotice\t\t\t達標：接卡後有講分工 連 3 天到目標（100%，目標 90%）\t\nact\t\t\t開著的卡沒卡住 只有 50%（目標 90%），主要是 #4×1、#3×1：補機制\t|boss",
        &[&t1],
    );
    let md_ = |d: &str| d.split_once('-').map_or(String::new(), |x| x.1.to_string());
    let c1b: Vec<String> = flines(&tm.join("1.tsv")).iter().map(|x| x.split_once('\t').map_or(String::new(), |y| y.1.to_string())).collect();
    t.check(
        "office metrics: text (today, each machine, the trend, 沒量到); measured once a day (again: nothing added)",
        m1.lines().take(4).any(|x| x == "  各台：mac 33%（1/3）、far 50%（1/2）、gone 沒量到")
            && m1.lines().any(|x| x == "hc send 自己標卡：55%（5/9），目標 90%，沒到：t4×2、t2×1、far/t2×1")
            && m1.lines().any(|x| x == format!("  近 4 天：{} 50%、{} 100%、{} 100%、{} 100%", md_(&d3), md_(&d2), md_(&d1), md_(&d0)))
            && m1.lines().last() == Some("沒量到：gone（連不到那台，不算 0）")
            && n1 == 17
            && c1b == c1,
        &[&m1, &n1],
    );
    let mz = md.join("confz");
    kit_rs::os::cp_r(&mc, &mz);
    t.w(&mz.join("office-metrics.tsv"), format!("{d0}\tcommit\t0\t0\t-\t\n{d0}\tcommit@idle\t0\t0\t-\t\n{d0}\tcommit@gone\t-\t-\t-\t沒量到\n"));
    let z1 = ojh(t, At { cwd: &mw, conf: &mz }, &mh, &["office", "metrics"]);
    t.check(
        "office metrics: a machine reached with nothing that day (0/0): 沒有資料, not 沒量到 (only the one not reached is)",
        z1.lines().any(|x| x == "  各台：idle 沒有資料、gone 沒量到") && z1.lines().last() == Some("沒量到：gone（連不到那台，不算 0）"),
        &[&z1],
    );
    let j = jp(m2.text());
    let by = |n: &str| j["metrics"].arr().iter().find(|x| x["name"].s() == n).cloned().unwrap_or(J::Bad);
    t.check(
        "office metrics --json: today, target, ok, miss, machines, trend (days with rows), unmeasured",
        j["date"].s() == d0
            && picks(&j["metrics"], &["name"]) == jp(r#"[["commit"],["send"],["split"],["flow"],["wait"],["ci"]]"#)
            && num(&by("send")["pct"], 55)
            && by("send")["ok"] == J::Bool(false)
            && by("split")["ok"] == J::Bool(true)
            && by("send")["miss"][0] == jp(r#"{"who":"t4","n":2}"#)
            && by("commit")["machines"] == jp(r#"[{"machine":"mac","yes":1,"all":3,"pct":33},{"machine":"far","yes":1,"all":2,"pct":50},{"machine":"gone","yes":null,"all":null,"pct":null}]"#)
            && picks(&by("split")["trend"], &["pct"]) == jp("[[50],[100],[100],[100]]")
            && by("split")["machines"] == jp("[]")
            && j["unmeasured"] == jp(r#"["gone"]"#),
        &[&m2],
    );
    let rc_ = m3.lines().filter(|x| x.starts_with("commit")).map(|x| cut(x, &[1, 3, 4])).collect::<Vec<_>>().join("\n");
    let rs_ = m3.lines().filter(|x| x.starts_with("send")).collect::<Vec<_>>().join("\n");
    t.check(
        "office metrics --raw: this machine's part (commits: sha, Task or not, Herdr:; each tab's sends); report: one line, --json metrics; --days 0, a word: usage",
        rc_ == "commit\t0\t\ncommit\t0\tmac/t4\ncommit\t1\tmac/t2"
            && rs_ == "send\tt2\t2\t0\t1\nsend\tt4\t0\t1\t1"
            && m4.lines().any(|x| x == "昨天的指標沒到目標：commit 有寫 Task 25%、hc send 自己標卡 55%、開著的卡沒卡住 50%、說在等的行動有 --wait 50%、CI 紅後卡上有討論 50%（kit office metrics 看）")
            && jp(m5.text())["metrics"].s().starts_with("昨天的指標沒到目標：")
            && r1 != 0
            && r2 != 0,
        &[&m3, &m4, &m5],
    );
    // ---------- patrol: the same thing done 3 times on a card: an action 做成機制 for who took it, once (kit 0.32.8, kit api 1.55) ----------
    let rp = tt.join("repeat");
    let (rw, rc) = (rp.join("w"), rp.join("conf"));
    mkd(&rw);
    let n = now();
    t.w(&rc.join("notes/tasks/1.tsv"), format!("{n}\tnew\t\t\t修 PR\tkit\n{n}\ttake\tdev\tt7\t\t\n{}\treply\tdev\tt7\t重新 approve PR #12（sha abc1234def）\t\n{}\treply\tdev\tt7\t重新approve PR #13, sha 9f8e7d6c5b\t\n{n}\tact\tdev\tt7\t重新 approve PR #14 sha 1234567\t|\n{n}\treply\tdev\tt7\t收到\t\n{n}\treply\tdev\tt7\t收到\t\n{n}\treply\tdev\tt7\t收到\t\n", n - 7200, n - 3600)); // (an hour apart: not a resend)
    t.w(&rc.join("notes/tasks/2.tsv"), format!("{n}\tnew\t\t\t做完的\t\n{n}\treply\t\t\t同一句話同一句話\t\n{n}\treply\t\t\t同一句話同一句話\t\n{n}\treply\t\t\t同一句話同一句話\t\n{n}\tdone\t\t\tx\t\n"));
    let rc3 = rp.join("conf3");
    kit_rs::os::cp_r(&rc, &rc3);
    let ra = At { cwd: &rw, conf: &rc };
    let o1 = ok(t, ra, &["office", "patrol"]);
    let o2 = oj(t, ra, &["office", "patrol", "--json"]);
    let o3 = oj(t, At { cwd: &rw, conf: &rc3 }, &["office", "patrol", "--json"]);
    let r1 = rc.join("notes/tasks/1.tsv");
    let l1 = flines(&r1);
    let tail2 = l1.iter().skip(l1.len().saturating_sub(2)).map(|x| cut(x, &[2, 3, 4, 5, 6])).collect::<Vec<_>>().join("\n");
    t.check(
        "office patrol: the same words 3 times (shas, digits, punctuation, spaces left out; short ones and done cards not): an action 做成機制 for who took it, written by kit (no tab: #492), a notice, said; again: not added twice",
        o1.lines().next() == Some("任務 #1 同一件事做了 3 次：重新 approve PR #12（sha abc1234def）→ 加了行動『做成機制』")
            && tail2 == "act\tkit\t\t做成機制：重新 approve PR #12（sha abc1234def）（巡邏加的：這張卡上同樣的話出現 3 次，前面是第一次的原話，可能截短。要做的：改成程式或排程做，下次不用人記得；已經有程式在做、或只是固定用字，就 drop、寫一句為什麼）\t|dev\nnotice\tkit\t\t巡邏：同一件事做了 3 次：重新 approve PR #12（sha abc1234def） → 加了行動『做成機制』\t"
            && jp(o2.text())["repeats"] == jp("[]")
            && jp(o3.text())["repeats"] == jp(r#"[{"id":1,"text":"重新 approve PR #12（sha abc1234def）","count":3}]"#)
            && cnt(&r1, "\t做成機制：") == 1
            && flines(&rc.join("notes/tasks/2.tsv")).len() == 5,
        &[&o1, &tail2, &o2, &o3],
    );
    // a program's message on a card (a probe through hc: home/jay, no tab) 3 times: not someone doing it again (#90 action 30)
    let rq = tt.join("repeat2");
    let (qw, qc) = (rq.join("w"), rq.join("conf"));
    mkd(&qw);
    let n = now();
    let mut s = format!("{n}\tnew\t\t\t下單線\tqt\n{n}\ttake\tdev\tt7\t\t\n");
    for _ in 0..3 {
        s += &format!("{n}\treply\t\thome/jay\t[#qt #1] 下單線探針（387）：恢復正常\t\n");
    }
    t.w(&qc.join("notes/tasks/1.tsv"), &s);
    let q1 = ok(t, At { cwd: &qw, conf: &qc }, &["office", "patrol"]);
    t.check(
        "office patrol: a program's message 3 times (home/jay, no tab): not a repeat, no 做成機制",
        !q1.has("同一件事做了") && !t.read(&qc.join("notes/tasks/1.tsv")).contains("做成機制"),
        &[&q1],
    );
    // #152 action 74 (kit-rs): the same words 3 times within 30 minutes: a resend, not a repeat; done 3 times an hour apart by another tab:
    // 做成機制 for that tab (who wrote them most), not the card's owner, its title cut where a phrase ends
    let rr = tt.join("repeat3");
    let (rrw, rrc) = (rr.join("w"), rr.join("conf"));
    mkd(&rrw);
    let n = now();
    let tx = "setup 588 照新底重出：線上 app-ci 換過了，原本的底是 1a2b3c4d，現在 300add06，你的 .new 要照新底重出再送審";
    let mut s = format!("{n}\tnew\t\t\t重送\tkit\n{n}\ttake\tdev\tt7\t\t\n");
    for i in [20, 10, 0] {
        s += &format!("{}\tfyi\t\thome/t2\t同一則通知重送了三次在三十秒內\t\n", n - i);
    }
    t.w(&rrc.join("notes/tasks/1.tsv"), &s);
    let mut s = format!("{n}\tnew\t\t\t重出\tkit\n{n}\ttake\tdev\tt7\t\t\n");
    for i in [7200, 3600, 0] {
        s += &format!("{}\treply\t\tt56k\t{tx}\t\n", n - i);
    }
    t.w(&rrc.join("notes/tasks/2.tsv"), &s);
    let r3 = ok(t, At { cwd: &rrw, conf: &rrc }, &["office", "patrol"]);
    let acts = flines(&rrc.join("notes/tasks/2.tsv")).iter().filter(|x| x.contains("\tact\t")).map(|x| cut(x, &[5, 6])).collect::<Vec<_>>().join("\n");
    t.check(
        "office patrol (#152 action 74): 3 times in 30 seconds: a resend, no 做成機制; 3 times an hour apart by t56k: 做成機制 for t56k (not the owner dev), cut where a phrase ends",
        !t.read(&rrc.join("notes/tasks/1.tsv")).contains("做成機制") && acts == "做成機制：setup 588 照新底重出：線上 app-ci 換過了（巡邏加的：這張卡上同樣的話出現 3 次，前面是第一次的原話，可能截短。要做的：改成程式或排程做，下次不用人記得；已經有程式在做、或只是固定用字，就 drop、寫一句為什麼）\t|t56k",
        &[&r3, &t.read(&rrc.join("notes/tasks/2.tsv"))],
    );
    // (#1046; #1041 got 做成機制 for each) a review of another PR or commit each time is not the same thing done again
    let ro = tt.join("repeat4");
    let (row, roc) = (ro.join("w"), ro.join("conf"));
    mkd(&row);
    let mut s = format!("{n}\tnew\t\t\t審稿\tkit\n{n}\ttake\tdev\tt7\t\t\n");
    for (i, pr, sha) in [(7200, 313, "677f963f14a70d56"), (3600, 314, "4178b20f7ec65f60"), (0, 317, "1998c5a244716b45")] {
        s += &format!("{0}\tact\tdev\tt7\t送審 PR {pr}：審過就收，合併由程式做\t|dev\n{0}\treply\t\tt56k\t內容看過 {sha}\t\n", n - i);
    }
    t.w(&roc.join("notes/tasks/1.tsv"), &s);
    let r4 = ok(t, At { cwd: &row, conf: &roc }, &["office", "patrol"]);
    t.check(
        "office patrol (#1046): three PRs sent for review, three commits read, an hour apart: no 做成機制",
        !r4.has("同一件事做了") && !t.read(&roc.join("notes/tasks/1.tsv")).contains("做成機制"),
        &[&r4],
    );
    // (#644) a recurring rule opens the same action each round and its owner reports each: a mechanism already; the same by hand on another card still counts
    let re = tt.join("repeat5");
    let (rew, rec) = (re.join("w"), re.join("conf"));
    mkd(&rew);
    let (mut s1, mut s2) = (format!("{n}\tnew\t\t\t字幕\tkit\n{n}\ttake\tdev\tt7\t\t\n"), format!("{n}\tnew\t\t\t手動\tkit\n{n}\ttake\tdev\tt7\t\t\n"));
    for (k, i) in [(1, 14400), (2, 7200), (3, 0)] {
        s1 += &format!("{0}\tact\tdev\tt7\t定期翻譯字幕，存完記一行\t|t56k\n{0}\teveryrun\tdev\tt7\t\t1|{k}\n{0}\treply\tmedia\tt56k\t字幕翻譯存好了 id={k}\t\n{0}\tactdone\tmedia\tt56k\t\t{k}\n", n - i);
        s2 += &format!("{0}\tact\tdev\tt7\t手動翻譯字幕，存完記一行\t|t56k\n{0}\treply\tmedia\tt56k\t字幕手動存好了 id={k}\t\n", n - i);
    }
    t.w(&rec.join("notes/tasks/1.tsv"), &s1);
    t.w(&rec.join("notes/tasks/2.tsv"), &s2);
    let r5 = ok(t, At { cwd: &rew, conf: &rec }, &["office", "patrol"]);
    t.check(
        "office patrol (#644): the same action opened 3 times by a recurring rule, reported each time: no 做成機制; both by hand 3 times: 做成機制",
        !t.read(&rec.join("notes/tasks/1.tsv")).contains("做成機制") && t.read(&rec.join("notes/tasks/2.tsv")).contains("\tact\tdev\t") && t.read(&rec.join("notes/tasks/2.tsv")).contains("做成機制：手動翻譯字幕") && t.read(&rec.join("notes/tasks/2.tsv")).contains("做成機制：字幕手動存好了"),
        &[&r5, &t.read(&rec.join("notes/tasks/1.tsv")), &t.read(&rec.join("notes/tasks/2.tsv"))],
    );
    // patrol: 3 cards of one channel stuck 4 hours or more (not yours to decide): one card for the supervisor to find the root cause, once (jay 12/8)
    let rca = tt.join("rca");
    let (aw, ac) = (rca.join("w"), rca.join("conf"));
    mkd(&aw);
    t.w(&ac.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    let o = now() - 18000;
    for n in 1..=3 {
        t.w(&ac.join(format!("notes/tasks/{n}.tsv")), format!("{o}\tnew\t\t\t卡 {n}\tqt-app\n{o}\ttake\tdev\tt7\t\t\n"));
    }
    t.w(&ac.join("notes/tasks/4.tsv"), format!("{o}\tnew\t\t\t別的頻道\tweb\n{o}\ttake\tdev\tt7\t\t\n"));
    let aa = At { cwd: &aw, conf: &ac };
    let r1 = okh(t, aa, &fhc, &["office", "patrol"]);
    let r2 = ojh(t, aa, &fhc, &["office", "patrol", "--json"]);
    let c5 = flines(&ac.join("notes/tasks/5.tsv"));
    let rt = cat(t, &ac.join("notes/tasks/rca.tsv")).lines().map(|x| cut(x, &[1, 2])).collect::<Vec<_>>().join("\n");
    let phr = "找共同的根因、改成機制：#3 #2 #1（很久沒有動靜 3 張）";
    t.check(
        "office patrol: 3 cards of #qt-app quiet 5 hours: a root-cause card (an action for the supervisor, woken), once; #web's one card: none",
        r1.has("開了任務 #5 找根因：#qt-app 3 張卡（很久沒有動靜 3 張）")
            && c5.first().map(|x| cut(x, &[2, 5, 6])).as_deref() == Some("new\t根因：#qt-app 的 3 張卡卡住超過 4 小時（很久沒有動靜 3 張）\tqt-app")
            && c5.iter().any(|x| x.find("\tact\t").is_some_and(|i| x[i..].contains(phr)) && x.ends_with("\t|boss"))
            && rt == "qt-app\t5"
            && !ac.join("notes/tasks/6.tsv").exists()
            && jp(r2.text())["stuck"].len() > 0,
        &[&r1, &c5.join("\n"), &rt, &r2],
    );
    // (#365 action 4 ③) a 緊急 card worked on: the quiet cards make way (not stuck, no root-cause card); it quiet itself: as before
    let (ww, wc) = (tt.join("way/w"), tt.join("way/conf"));
    mkd(&ww);
    t.w(&wc.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    for n in 1..=3 {
        t.w(&wc.join(format!("notes/tasks/{n}.tsv")), format!("{o}\tnew\t\t\t卡 {n}\tqt-app\n{o}\ttake\tdev\tt7\t\t\n"));
    }
    let up = |x: i64| format!("{x}\tnew\t\t\t急的\tweb\n{x}\tset\t\t\t緊急\tlevel\n{x}\ttake\tdev\tt7\t\t\n");
    t.w(&wc.join("notes/tasks/4.tsv"), up(now()));
    let wa = At { cwd: &ww, conf: &wc };
    let w1 = okh(t, wa, &fhc, &["office", "patrol"]);
    let n1 = wc.join("notes/tasks/5.tsv").exists();
    t.w(&wc.join("notes/tasks/4.tsv"), up(o));
    let w2 = okh(t, wa, &fhc, &["office", "patrol"]);
    t.check(
        "office patrol: a 緊急 card worked on: the cards only quiet make way, no root-cause card; that card quiet too: the cards are stuck as before",
        w1.has("讓路給緊急的 #4：#3 #2 #1（") && !w1.has("找根因") && !n1 && !w2.has("讓路") && w2.has("開了任務 #5 找根因：#qt-app 3 張卡"),
        &[&w1, &w2],
    );
    // patrol: a card not done that no tab took 4 hours after it was opened: the supervisor takes it and is told (#185)
    let bt = tt.join("bosstake");
    let (bw, bc) = (bt.join("w"), bt.join("conf"));
    mkd(&bw);
    t.w(&bc.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    let (o, y) = (now() - 18000, now() - 3600);
    let bf = |n: u32| bc.join(format!("notes/tasks/{n}.tsv"));
    t.w(&bf(1), format!("{o}\tnew\t\t\t沒人接\tweb\n"));
    t.w(&bf(2), format!("{o}\tnew\t\t\t有人接\tweb\n{o}\ttake\tdev\tt7\t\t\n"));
    t.w(&bf(3), format!("{y}\tnew\t\t\t才一小時\tweb\n"));
    t.w(&bf(4), format!("{o}\tnew\t\t\t做完了\tweb\n{o}\tdone\t\t\tx\t\n"));
    t.w(&bf(5), format!("{o}\tnew\t\t\t接了又放\tweb\n{o}\ttake\tdev\tt7\t\t\n{o}\toff\tdev\tt7\t\t\n"));
    t.w(&bf(6), format!("{o}\tnew\t\t\t派了行動\tweb\n{o}\tact\tdev\tt7\t做一\t|home/t1d\n")); // (#198: an open action given to a tab, a goal card: someone has it)
    t.w(&bf(7), format!("{o}\tnew\t\t\t目標卡\tweb\n{o}\tset\tdev\tt7\tt2|1|x|y\tgoalcard\n"));
    // (#150 action 83) nothing on it but a question to jay still asked (a Natasha question's card): waiting on jay; its question gone: untaken
    t.w(&bf(8), format!("{o}\tnew\t\t\t站長的題\tweb\n{o}\task\t\thome/natasha\t要你決定\tq8\n"));
    t.w(&bf(9), format!("{o}\tnew\t\t\t題收了\tweb\n{o}\task\t\thome/natasha\t要你決定\tq9\n"));
    t.w(&lg, "");
    let ba = At { cwd: &bw, conf: &bc };
    ok(t, ba, &["pending", "add", "--no-task", "t", "--keep", "--id", "q8", "要你決定"]);
    let b1 = okh(t, ba, &fhc, &["office", "patrol"]);
    let b2 = okh(t, ba, &fhc, &["office", "patrol"]);
    let log = cat(t, &lg);
    let i1 = b1.text().find("任務 #1 5 小時前開的，沒人接：交給 boss");
    t.check(
        "office patrol: cards no tab took 4 hours after opened (one let go too, one whose question to jay is gone): the supervisor takes them, told over hc; taken, an hour old, done, only a question to jay still asked (#150 action 83): not; again: not twice",
        i1.is_some_and(|i| b1.text()[i..].contains("任務 #5 5 小時前開的，沒人接：交給 boss"))
            && !b2.has("沒人接")
            && [1, 5, 9].iter().all(|n| cnt(&bf(*n), "\ttake\tboss\tt3\t") == 1)
            && [2, 3, 4, 8].iter().all(|n| cnt(&bf(*n), "\ttake\tboss") == 0)
            && log.lines().any(|x| x.find("t3 ").is_some_and(|i| x[i..].contains("巡邏：這張卡 5 小時前開的，到現在都沒有人接，交給主管接"))),
        &[&b1, &b2, &log],
    );
    t.check(
        "office patrol: a card with an open action given to a tab, a goal card: not handed to the supervisor (#198: #158 was home/t1d's)",
        cnt(&bf(6), "\ttake\t") == 0 && cnt(&bf(7), "\ttake\t") == 0 && !b1.has("任務 #6 ") && !b1.has("任務 #7 "),
        &[&b1],
    );
    // a card started with its split made already: the channel line says who does what, no one is to answer it (#198: #101-#108 listed 還沒回 for hours)
    let bc3 = bt.join("conf3");
    t.w(&bc3.join("notes/channels/web.tsv"), format!("{o}\tsay\tdev\tt7\t[#web #1] 開工：沒人接。分工：前端（t7）\t\n{o}\tsay\tdev\tt7\t誰可以看一下登入頁？\t\n{o}\tsay\t\t\t[#web #2] 開工：會議卡。請回自己接哪塊：kit task act 2 \"…\" --agent <你>，或 kit task say 2 --kind reply 回意見\t\n"));
    let c1 = oj(t, At { cwd: &bw, conf: &bc3 }, &["office", "patrol", "--json"]);
    t.check(
        "office patrol: a 開工 line whose split was made already, or the split meeting's own line (#492), is not a question waiting (a real one still is)",
        picks(&sel(&jp(c1.text())["stuck"], |x| x["why"].s() == "channel"), &["msg"]) == jp("[[2]]"),
        &[&c1],
    );
    // patrol: a tab stopped half an hour with actions of its own not waiting for anything (touched or not): woken, once an hour;
    // woken twice and still stopped: the supervisor told (jay 12/9 00:4x: 「現在都沒人動了」, #185)
    let hd = tt.join("held");
    let (hw, hc, hh) = (hd.join("w"), hd.join("conf"), hd.join("hc"));
    mkd(&hw);
    t.w(&hc.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    t.w(&hc.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&hc.join("tabs/t8/tab.tsv"), "agent\tqa\n");
    let o = now() - 3600;
    fake(t, &hh, &FHD.replace("@O@", &o.to_string()));
    let hl = hh.join("log");
    t.w(&hc.join("notes/tasks/1.tsv"), format!("{o}\tnew\t\t\t卡一\tweb\n{o}\ttake\tdev\tt7\t\t\n{o}\tact\tdev\tt7\t修登入頁\t|dev\n{o}\treply\tdev\tt7\t在改了\t\n{o}\tact\tdev\tt7\t等 CI\t|dev\n{o}\twait\tdev\tt7\tci:abc1234\t2|\n"));
    t.w(&hc.join("notes/tasks/2.tsv"), format!("{o}\tnew\t\t\t卡二\tweb\n{o}\ttake\tqa\tt8\t\t\n{o}\tact\tqa\tt8\t測登入頁\t|qa\n"));
    let ha = At { cwd: &hw, conf: &hc };
    t.w(&hl, "");
    let h1 = okh(t, ha, &hh, &["office", "patrol"]);
    let l1 = cat(t, &hl);
    t.w(&hl, "");
    okh(t, ha, &hh, &["office", "patrol"]);
    let l2 = cat(t, &hl);
    let tb = (now() - 4000).to_string();
    remap(t, &hc.join("notes/tasks/held.tsv"), |c| {
        if c.len() > 2 {
            c[1] = tb.clone();
            c[2] = "2".into();
        }
    });
    t.w(&hl, "");
    let h3 = okh(t, ha, &hh, &["office", "patrol"]);
    let l3 = cat(t, &hl);
    t.check(
        "office patrol: a tab stopped an hour with an action of its own not waiting (touched too): told which (the one waiting: not; a working tab: not); again within the hour: not; told twice already: the supervisor (#185)",
        h1.has("叫醒 dev：停了 60 分，1 項沒在等東西")
            && l1.contains(" t7 巡邏：你停了 60 分，卡上還有 1 項派給你、沒在等東西的行動：#1 行動 1：修登入頁。")
            && !l1.contains(" t8 ")
            && !l2.contains("巡邏：你停了")
            && h3.has("dev 停著叫不動：交給 boss（1 項）")
            && l3.contains(" t3 巡邏：dev 停了 60 分，手上 1 項沒在等東西的行動，叫了兩次沒動：請改派或收卡"),
        &[&h1, &l1, &h3, &l3],
    );
}

/// local midnight today (date '+%s %H %M %S'), and noon yesterday (Y: 12 hours before it)
fn midnight() -> (i64, i64) {
    let d = kit_rs::sh::date(&["+%s %H %M %S"]).unwrap_or_default();
    let v: Vec<i64> = d.split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
    let mb = match v[..] {
        [s, h, m, x] => s - h * 3600 - m * 60 - x,
        _ => 0,
    };
    (mb, mb - 43200)
}

// ---------- Windows (tests/ps/office.ps1) ----------

// office.ps1's fake hc: --help says --ttl, get: idle, the rest logged ("HH:MM " out); put says where the file landed
const FAKE_PS1: &str = r#"if ($args -contains '--help') { [Console]::Out.WriteLine('--ttl'); exit 0 }; if ($args[0] -ceq 'get') { [Console]::Out.WriteLine('{"pid": 1, "status": "idle"}'); exit 0 }; [IO.File]::AppendAllText((Join-Path $env:FH 'log'), [regex]::new(' [0-2][0-9]:[0-5][0-9] ').Replace(($args -join ' '), ' ', 1) + "`n"); if ($args[0] -ceq 'put') { [Console]::Out.WriteLine('{"path": "/in/' + $args[1] + '/' + (Split-Path -Leaf $args[2]) + '"}') } else { [Console]::Out.WriteLine('{"queued":true}') }; exit 0
"#;

/// a value as PowerShell's "$($x)" prints it (null: "", True/False, a whole number without .0)
fn pv(x: &J) -> String {
    match x {
        J::Null | J::Bad => String::new(),
        J::Bool(b) => if *b { "True" } else { "False" }.into(),
        J::Num(n) if n.fract() == 0.0 => format!("{}", *n as i64),
        J::Num(n) => n.to_string(),
        J::Str(s) => s.clone(),
        _ => format!("{x}"),
    }
}
/// @($a | ForEach-Object { "$($_.k1):$($_.k2)…" }) -join ','
fn psj(a: &J, keys: &[&str]) -> String {
    a.arr().iter().map(|e| keys.iter().map(|k| pv(&e[*k])).collect::<Vec<_>>().join(":")).collect::<Vec<_>>().join(",")
}
/// Lines N: a card's lines, each split at its tabs
fn lines_of(p: &Path) -> Vec<Vec<String>> {
    flines(p).iter().map(|l| l.split('\t').map(String::from).collect()).collect()
}
fn ln(l: &[Vec<String>], i: isize, k: usize) -> String {
    let i = if i < 0 { l.len() as isize + i } else { i };
    if i < 0 {
        return String::new();
    }
    l.get(i as usize).and_then(|x| x.get(k)).cloned().unwrap_or_default()
}

fn win(t: &mut Ctx) {
    let tt = t.dir();
    let of = tt.join("office");
    let (wd, conf, fh) = (of.join("Office"), of.join("conf"), of.join("fakehc"));
    let mut td = conf.join("notes/tasks");
    mkd(&wd);
    t.git(&wd, &["init", "-q"]);
    t.w(&conf.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    t.w(&conf.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&fh.join("fake.ps1"), FAKE_PS1);
    let ps = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
    t.w(&fh.join("bin/hc.cmd"), format!("@\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{}\" %*\r\n", ps.display(), fh.join("fake.ps1").display()));
    t.env("FH", &fh);
    let hb = fh.join("bin");
    let lg = fh.join("log");
    // (#601) the patrol's own hc ls (the usage stall, the Claude account switch: Windows too now) is no message
    let log = |t: &Ctx| t.read(&lg).lines().filter(|x| !x.is_empty() && *x != "ls --json").map(String::from).collect::<Vec<_>>();
    let at = At { cwd: &wd, conf: &conf };
    let f = |td: &Path, n: &str| td.join(format!("{n}.tsv"));

    let o = ojh(t, at, &hb, &["office", "say", S, "--json"]);
    let j = jp(o.text());
    let l = lines_of(&f(&td, "1"));
    let ti = ln(&l, 0, 4);
    t.check(
        "office say: a task (title cut to 80 bytes, whole characters), the sentence its first reply, a notice; sent to the boss tab",
        o.rc == 0
            && num(&j["id"], 1)
            && j["boss"].s() == "boss"
            && j["tab"].s() == "t3"
            && j["sent"] == J::Bool(true)
            && l.len() == 3
            && ln(&l, 0, 1) == "new"
            && ln(&l, 0, 5) == "office"
            && ti.len() <= 80
            && ti.len() > 76
            && S.starts_with(&ti)
            && ln(&l, 1, 1) == "reply"
            && ln(&l, 1, 4) == S
            && ln(&l, 2, 1) == "notice"
            && ln(&l, 2, 4) == "交給主管 boss（t3）"
            && ln(&l, 2, 5) == "boss",
        &[&o],
    );
    let lo = log(t);
    t.check(
        "office say: hc gets [#channel #N] 新的一句話 and the office steps, keyed by the notice line",
        lo.len() == 1
            && rx(&format!("send --json --queue --key task:1:{{n}}:3 t3 [#office #1] 新的一句話：{S}。照辦公室流程：問清楚（kit pending add --task 1 --choice …）、寫目標和怎麼驗（kit task set 1 goal|verify …）、拆行動派工（kit task act 1 … --agent …；kit task say 1 --to …）。"), &lo[0], true),
        &[&lo.join("\n")],
    );
    let o = ok(t, at, &["office", "say", "短的", "--channel", "home"]);
    t.check(
        "office say: the boss tab not reached: said, kept, exit 0",
        o.rc == 0 && o.has("開了任務 #2：短的\n") && o.has("交給主管 boss（t3），沒送到") && ln(&lines_of(&f(&td, "2")), 0, 5) == "home",
        &[&o],
    );
    t.w(&conf.join("office.conf"), "# who is the boss\nboss=lead\r\n");
    let o = oj(t, at, &["office", "say", "沒有主管格", "--json"]);
    let st = oj(t, at, &["status", "--json"]);
    let (j, sj) = (jp(o.text()), jp(st.text()));
    let s = st.text();
    t.check(
        "office say: no tab bound to office.conf's boss: a notice, not sent, exit 0; status --json: office",
        st.rc == 0
            && num(&j["id"], 3)
            && j["boss"].s() == "lead"
            && j["tab"].is_null()
            && j["sent"] == J::Bool(false)
            && ln(&lines_of(&f(&td, "3")), 2, 4) == "還沒有主管格（office.conf 的 boss=）"
            && sj["office"]["boss"].s() == "lead"
            && sj["office"]["tab"].is_null()
            && s.contains("\"tasks\": [")
            && s.find("\"office\": {\"boss\": \"lead\", \"tab\": null},").zip(s.find("\"tasks\": [")).is_some_and(|(a, b)| a > b),
        &[&o, &st],
    );
    t.w(&conf.join("office.conf"), "boss=Lead\n");
    let e1 = oj(t, at, &["office", "say", "x", "--json"]);
    let z = "0".repeat(301);
    let e2 = oj(t, at, &["office", "say", &z, "--json"]);
    let e3 = ok(t, at, &["office", "say", "x", "--channel", "Bad.Name"]);
    let e4 = ok(t, at, &["office", "say"]);
    t.check(
        "office say: a bad boss name, too long, a bad channel, nothing to say: refused, no task made",
        e1.rc != 0 && jp(e1.text())["error"]["code"].s() == "usage" && e2.rc != 0 && jp(e2.text())["error"]["code"].s() == "too-long" && e3.rc != 0 && e3.has("頻道名稱") && e4.rc != 0 && !f(&td, "4").exists(),
        &[&e1, &e2, &e3, &e4],
    );
    let _ = std::fs::remove_file(conf.join("office.conf"));
    let st = oj(t, at, &["status", "--json"]);
    let sj = jp(st.text());
    t.check("status --json: no office.conf: boss and its bound tab", sj["office"]["boss"].s() == "boss" && sj["office"]["tab"].s() == "t3", &[&st]);

    // patrol, on a fake clock: lines written 3 hours back
    let o = now() - 10800;
    t.w(&f(&td, "7"), format!("{o}\tnew\t\t\t卡住的\toffice\n{o}\ttake\tdev\tt7\t\t\n{o}\tact\t\t\t一\t|\n{o}\tact\tdev\tt7\t二\t1|\n{o}\tactdone\t\t\t一\t1\n{o}\task\tdev\tt7\t要你決定\tq1\n"));
    t.w(&f(&td, "8"), format!("{o}\tnew\t\t\t沒人接\t\n"));
    ok(t, at, &["pending", "add", "--no-task", "t", "--keep", "--id", "q1", "要你決定"]); // (its ask line: in 7.tsv above)
    let pf = conf.join("notes/pending/q1");
    let mut pl: Vec<String> = t.read(&pf).split('\n').map(String::from).collect();
    if pl.len() > 3 {
        pl[3] = o.to_string();
    }
    t.w(&pf, pl.join("\n"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    let j = jp(p.text());
    t.check(
        "office patrol --json: taken and quiet 2h (idle), an action whose after are done 2h (act); not a new one, nor one asked of you 1h ago (#335: it waits on you)",
        p.rc == 0 && psj(&j["stuck"], &["id", "why", "text"]) == "7:idle:卡住的,7:act:二" && num(&j["stuck"][0]["since"], o * 1000),
        &[&p],
    );
    let p = ok(t, at, &["office", "patrol"]);
    t.check("office patrol: one line each", p.text() == "#7 很久沒有動靜（3 小時前起）：卡住的\n#7 等的行動都做完了還沒開始（3 小時前起）：二\n等站長答才能收的卡：\n  #7 q1「要你決定」（3 小時前起，沒有期限：要站長本人答）", &[&p]);
    // #286: patrol did not run for ~3 h (the Mac down): not counted, nothing stuck; the gap in down.tsv
    t.w(&conf.join("patrol.beat"), format!("{}\n", o + 60));
    let p = ok(t, at, &["office", "patrol"]);
    let dw = t.read(&conf.join("down.tsv"));
    t.check(
        "office patrol: the hours patrol did not run are not counted: nothing stuck; down.tsv has the gap",
        p.text() == "（沒有卡住的任務）\n等站長答才能收的卡：\n  #7 q1「要你決定」（3 小時前起，沒有期限：要站長本人答）" && dw.split('\t').next() == Some(&*(o + 60).to_string()),
        &[&p, &dw],
    );
    let _ = std::fs::remove_file(conf.join("down.tsv"));
    let _ = std::fs::remove_file(conf.join("patrol.beat"));
    let p = oj(t, at, &["office", "patrol", "--idle", "600", "--json"]);
    t.check("office patrol --idle MIN: the idle window (an ask of you: not stuck, #335)", p.rc == 0 && jp(p.text())["stuck"].len() == 0, &[&p]);
    let p = okh(t, at, &hb, &["office", "patrol", "--nudge", "--json"]); // (2>&1: only the JSON)
    let j = jp(p.text());
    let lo = log(t).join("\n");
    t.check(
        "office patrol --nudge --json: only the JSON (stderr too); said to the takers through kit task say, a reply line each; ask (waits on you, #335): not stuck, not said",
        j["stuck"].len() == 2
            && log(t).len() == 3
            && !lo.contains("問的事還沒有回")
            && lo.contains("t7 [#office #7] 巡邏：很久沒有動靜，現在卡在哪？")
            && lo.contains("t7 [#office #7] 巡邏：等的行動都做完了還沒開始，現在卡在哪？")
            && lines_of(&f(&td, "7")).iter().filter(|x| x.get(1).is_some_and(|k| k == "reply") && x.get(4).is_some_and(|k| k.starts_with("巡邏："))).count() == 2,
        &[&p, &lo],
    );
    let p = okh(t, at, &hb, &["office", "patrol", "--nudge"]);
    t.check("office patrol --nudge again within the idle window: still listed, not said again", p.lines().filter(|x| x.starts_with("#7 ")).count() == 2 && log(t).len() == 3, &[&p]);
    let e1 = oj(t, at, &["office", "patrol", "--idle", "x", "--json"]);
    let e2 = ok(t, at, &["office", "patrol", "extra"]);
    t.check("office patrol: --idle not digits, a word: refused", e1.rc != 0 && jp(e1.text())["error"]["code"].s() == "usage" && e2.rc != 0, &[&e1, &e2]);
    let a = ok(t, at, &["api"]);
    t.check("api: 1.78", a.text() == "1.78", &[&a]);
    okh(t, at, &hb, &["office", "say", "登入頁改好了。"]);
    let lo = log(t).join("\n");
    t.check("office say: a sentence already ending in 。: no second 。", lo.contains("] 新的一句話：登入頁改好了。照辦公室流程："), &[&lo]);
    // patrol: a meeting waiting for replies (kit 0.27.0, kit api 1.32)
    t.w(&f(&td, "20"), format!("{o}\tnew\t\t\t開會的\toffice\n{o}\tmeet\t\t\t用哪個？\tdev,boss\n{o}\treply\tboss\tt3\t用 A\t\n"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    t.check(
        "office patrol: a meeting open the idle window with an agent not replied (meet)",
        psj(&sel(&jp(p.text())["stuck"], |x| num(&x["id"], 20)), &["why", "text", "since"]) == format!("meet:用哪個？:{}", o * 1000),
        &[&p],
    );
    t.w(&lg, "");
    let p = okh(t, at, &hb, &["office", "patrol", "--nudge"]);
    let lo = log(t);
    t.check(
        "office patrol --nudge: a meeting: a notice line, its question again to the agent not replied",
        lo.iter().filter(|x| x.ends_with("t7 [#office #20] 開會：用哪個？請用 kit task say 20 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。沒有終端機就用 kit-task 的 reply，卡號 20。")).count() == 1
            && !lo.iter().any(|x| x.contains(" t3 "))
            && t.read(&f(&td, "20")).ends_with("\tnotice\t\t\t巡邏：會議等回覆，現在卡在哪？\tdev\n")
            && p.has("任務 #20 會議 #1 再問一次：用哪個？"),
        &[&p, &lo.join("\n")],
    );
    // patrol: nudged twice in a row with nothing else on the card since: the third to the supervisor (kit 0.31.5, kit api 1.41)
    let pn = format!("{o}\treply\t\t\t巡邏：很久沒有動靜，現在卡在哪？\t\n");
    t.w(&f(&td, "21"), format!("{o}\tnew\t\t\t沒人動\toffice\n{o}\ttake\tdev\tt7\t\t\n{pn}{o}\treply\tdev\tt7\t在做\t\n{pn}{pn}"));
    let p = oj(t, at, &["office", "patrol", "--json"]);
    let s = sel(&jp(p.text())["stuck"], |x| num(&x["id"], 21));
    t.w(&lg, "");
    okh(t, at, &hb, &["office", "patrol", "--nudge"]);
    let l1 = log(t);
    okh(t, at, &hb, &["office", "patrol", "--nudge"]);
    t.check(
        "office patrol: nudged twice in a row (a line from the taker starts over): nudged 2, escalated; --nudge: to the supervisor, not the taker; not again within the window",
        s.len() == 1
            && s[0]["why"].s() == "idle"
            && num(&s[0]["nudged"], 2)
            && s[0]["escalated"] == J::Bool(true)
            && l1.len() == 1
            && l1[0].ends_with("t3 [#office #21] 巡邏：#21 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定")
            && log(t).len() == 1
            && ln(&lines_of(&f(&td, "21")), -1, 5) == "boss",
        &[&p, &l1.join("\n")],
    );
    // kit channel: a channel is a project, the repos it covers and its members (kit 0.30.0, kit api 1.37)
    let ch = of.join("chan");
    let (cw, chc) = (ch.join("Quark.Tech"), ch.join("conf"));
    mkd(&cw);
    t.git(&cw, &["init", "-q"]);
    let occ = chc.join("office.conf");
    t.w(&occ, "boss=boss\r\n");
    let kc = At { cwd: &cw, conf: &chc };
    let o1 = ok(t, kc, &["channel", "set", "qt-app", "--repo", "qt-app", "--repo", "quark-tech", "--agent", "t7f", "--agent", "home/t1p"]);
    let j = jp(oj(t, kc, &["channel", "join", "qt-app", "--agent", "dev", "--json"]).text());
    ok(t, kc, &["channel", "leave", "qt-app", "--agent", "home/t1p"]);
    ok(t, kc, &["channel", "set", "herdr", "--repo", "herdr-jay", "--agent", "dev"]);
    let oc = t.read(&occ);
    t.check(
        "channel set, join, leave: office.conf lines (the other lines kept, CRLF too), each member once",
        o1.rc == 0
            && o1.text() == "頻道 #qt-app：repo qt-app、quark-tech；成員 t7f、home/t1p"
            && j["agents"].arr().iter().map(|x| x.s()).collect::<Vec<_>>().join(",") == "t7f,home/t1p,dev"
            && oc == "boss=boss\r\nchannel.qt-app.repos=qt-app,quark-tech\nchannel.qt-app.agents=t7f,dev\nchannel.herdr.repos=herdr-jay\nchannel.herdr.agents=dev\n",
        &[&o1, &oc],
    );
    let o = oj(t, kc, &["task", "new", "在 quark-tech 開的", "--json"]);
    t.check("task new in a git repo a channel's repos= has: that channel", jp(o.text())["channel"].s() == "qt-app", &[&o]);
    ok(t, kc, &["task", "new", "別的", "--channel", "other"]);
    let o = oj(t, kc, &["channel", "list", "--json"]);
    let c = jp(o.text())["channels"].clone();
    t.check(
        "channel list --json: by name, the ones only on tasks too, tasks by state",
        psj(&c, &["name"]) == "herdr,other,qt-app"
            && c[2].keys() == ["name", "repos", "agents", "configured", "tasks", "lead", "lead_tab"]
            && psj(&c, &["lead"]) == "dev,boss,t7f"
            && c[2]["repos"] == jp(r#"["qt-app","quark-tech"]"#)
            && c[2]["agents"] == jp(r#"["t7f","dev"]"#)
            && c[2]["configured"] == J::Bool(true)
            && num(&c[2]["tasks"]["new"], 1)
            && num(&c[2]["tasks"]["done"], 0)
            && c[1]["configured"] == J::Bool(false)
            && num(&c[1]["tasks"]["new"], 1),
        &[&o],
    );
    let o = oj(t, kc, &["channel", "list", "--agent", "dev", "--json"]);
    t.check("channel list --agent: the channels it is a member of (several)", psj(&jp(o.text())["channels"], &["name"]) == "herdr,qt-app", &[&o]);
    let e1 = oj(t, kc, &["channel", "leave", "nope", "--agent", "dev", "--json"]);
    let r2 = ok(t, kc, &["channel", "set", "Bad"]).rc;
    t.check("channel: leave a channel not set (not_found), a bad name: refused", e1.rc != 0 && jp(e1.text())["error"]["code"].s() == "not_found" && r2 != 0, &[&e1, &r2]);
    let cl = oj(t, kc, &["channel", "list", "--json"]);
    let st = oj(t, kc, &["status", "--json"]);
    let sj = jp(st.text());
    t.check(
        "status --json: channels after office, each as kit channel list --json has it (kit 0.31.0, kit api 1.38)",
        format!(",{},", sj.keys().join(",")).contains(",office,channels,") && sj["channels"] == jp(cl.text())["channels"] && sj["channels"].len() == 3,
        &[&cl, &st],
    );
    // kit channel say|reply|show: talk in a channel, its lead answers, patrol chases what no one answered (kit 0.31.8, kit api 1.44)
    ok(t, kc, &["channel", "set", "herdr", "--lead", "boss"]);
    let o = oj(t, kc, &["channel", "list", "--json"]);
    t.check(
        "channel set --lead alone: only the lead= line (repos, members kept); lead: set, else the first member, else the supervisor",
        t.read(&occ).contains("channel.herdr.repos=herdr-jay\nchannel.herdr.agents=dev\nchannel.herdr.lead=boss\n") && psj(&jp(o.text())["channels"], &["name", "lead"]) == "herdr:boss,other:boss,qt-app:t7f",
        &[&o],
    );
    // kit channel set OLD --to NEW (#385): what names the old channel is the new one's; put back after, so the checks below stay as they were
    {
        let before = t.read(&occ);
        let no = oj(t, kc, &["channel", "set", "other", "--to", "herdr", "--json"]); // (a card not done is still in it)
        ok(t, kc, &["channel", "set", "old", "--repo", "old", "--agent", "dev"]);
        let bad = oj(t, kc, &["channel", "set", "old", "--to", "nope", "--json"]);
        let mv = ok(t, kc, &["channel", "set", "old", "--to", "herdr"]);
        let moved = t.read(&occ);
        let again = oj(t, kc, &["channel", "set", "old", "--repo", "x", "--json"]);
        let loopy = oj(t, kc, &["channel", "set", "herdr", "--to", "old", "--json"]);
        let nw = oj(t, kc, &["task", "new", "寫舊頻道的", "--channel", "old", "--json"]);
        let id = jp(nw.text())["id"].s().to_string();
        let id = if id.is_empty() { nw.text().split("\"id\": ").nth(1).unwrap_or("").chars().take_while(|c| c.is_ascii_digit()).collect() } else { id };
        let st = ok(t, kc, &["task", "set", &id, "channel", "old"]);
        let jo = oj(t, kc, &["channel", "join", "old", "--agent", "t7f", "--json"]);
        let (cl, ss) = (oj(t, kc, &["channel", "list", "--json"]), oj(t, kc, &["status", "--json"]));
        t.check(
            "channel set --to: new tasks, task set channel, join that name the old one are the new one's; neither list has it",
            mv.rc == 0
                && moved.contains("channel.old.to=herdr\n")
                && !moved.contains("channel.old.repos=")
                && jp(nw.text())["channel"].s() == "herdr"
                && st.text().contains("channel 改成：herdr")
                && jp(jo.text())["name"].s() == "herdr"
                && t.read(&occ).contains("channel.herdr.agents=dev,t7f\n")
                && psj(&jp(cl.text())["channels"], &["name"]) == "herdr,other,qt-app"
                && jp(ss.text())["channels"] == jp(cl.text())["channels"],
            &[&mv, &moved, &nw, &st, &jo, &cl, &ss],
        );
        let code = |o: &Out| jp(o.text())["error"]["code"].s().to_string();
        t.check(
            "channel set --to: refused with a card not done in it, to no channel, back to one that went into it; the old one is not set by mistake",
            code(&no) == "open" && code(&bad) == "not_found" && code(&loopy) == "usage" && code(&again) == "moved",
            &[&no, &bad, &loopy, &again],
        );
        let un = ok(t, kc, &["channel", "set", "old", "--to", "-"]);
        t.check("channel set --to -: the old name is its own again", un.rc == 0 && !t.read(&occ).contains("channel.old."), &[&un]);
        let _ = std::fs::remove_file(chc.join(format!("notes/tasks/{id}.tsv")));
        t.w(&occ, &before);
    }
    t.w(&chc.join("tabs/t9/tab.tsv"), "agent\tt7f\n");
    t.w(&chc.join("tabs/t3/tab.tsv"), "agent\tdev\n");
    let chl = chc.join("notes/channels");
    let qa = chl.join("qt-app.tsv");
    t.w(&lg, "");
    let j1 = jp(ojh(t, kc, &hb, &["channel", "say", "qt-app", "登入頁要用指紋嗎？", "--json"]).text());
    let j2 = jp(ojh(t, kc, &hb, &["channel", "say", "herdr", "誰管 herdr？", "--json"]).text());
    let lo = log(t);
    t.check(
        "channel say: kept (you: no agent, no tab), sent to the lead's tab; a lead with no tab: kept, sent false",
        num(&j1["id"], 1)
            && j1["lead"].s() == "t7f"
            && j1["sent"] == J::Bool(true)
            && t.read(&qa).contains("\tsay\t\t\t登入頁要用指紋嗎？\t\n")
            && lo.len() == 1
            && lo[0].ends_with("chan:qt-app:1 t9 [#qt-app] 使用者 問：登入頁要用指紋嗎？（回：kit channel reply qt-app 1 '…'）")
            && j2["lead"].s() == "boss"
            && j2["sent"] == J::Bool(false),
        &[&lo.join("\n")],
    );
    t.env("KIT_TAB", "t3");
    okh(t, kc, &hb, &["channel", "say", "qt-app", "dev 問"]);
    t.env("KIT_TAB", "t9");
    let j1 = jp(ojh(t, kc, &hb, &["channel", "reply", "qt-app", "2", "用 A", "--json"]).text());
    let j2 = jp(ojh(t, kc, &hb, &["channel", "reply", "qt-app", "1", "要", "--json"]).text());
    t.unenv("KIT_TAB");
    let sh = oj(t, kc, &["channel", "show", "qt-app", "--json"]);
    let lo = log(t);
    t.check(
        "channel reply: linked (answered); an agent asked: told in its tab; you asked: not sent",
        num(&j1["id"], 3)
            && num(&j1["reply_to"], 2)
            && j1["tab"].s() == "t3"
            && j1["sent"] == J::Bool(true)
            && j2["tab"].is_null()
            && j2["sent"] == J::Bool(false)
            && psj(&jp(sh.text())["messages"], &["id", "from", "reply_to", "answered"]) == "1:::True,2:dev::True,3:t7f:2:False,4:t7f:1:False"
            && lo.last().is_some_and(|x| x.ends_with("chan:qt-app:3 t3 [#qt-app] t7f 回你的 #2：用 A")),
        &[&sh, &lo.join("\n")],
    );
    ok(t, kc, &["channel", "say", "qt-app", "沒人回的"]);
    let o = now() - 10800;
    for e in std::fs::read_dir(&chl).into_iter().flatten().flatten() {
        if e.path().is_file() {
            remap(t, &e.path(), |c| c[0] = o.to_string());
        }
    }
    let p = oj(t, kc, &["office", "patrol", "--json"]);
    let s = sel(&jp(p.text())["stuck"], |x| x["why"].s() == "channel");
    t.w(&lg, "");
    okh(t, kc, &hb, &["office", "patrol", "--nudge"]);
    let lo = log(t);
    let sv: Vec<String> = s.arr().iter().map(|x| format!("{}:{}", psj(&J::Arr(vec![x.clone()]), &["channel", "msg", "lead", "nudged"]), pv(&J::Bool(x["id"].is_null())))).collect();
    t.check(
        "office patrol: unanswered channel questions (id null, channel, msg, lead); --nudge: the lead told, a nudge line",
        sv.join(",") == "herdr:1:boss:0:True,qt-app:5:t7f:0:True"
            && lo.iter().filter(|x| x.ends_with("--key chan:qt-app:5 --ttl 7200 t9 巡邏：#qt-app 的問題還沒回：沒人回的（回：kit channel reply qt-app 5 '…'）")).count() == 1
            && t.read(&qa).ends_with("\t5\n"),
        &[&p, &lo.join("\n")],
    );
    t.w(&cw.join("design.html"), "<h1>稿</h1>\n");
    t.w(&lg, "");
    t.env("KIT_TAB", "t3");
    let js = jp(ojh(t, kc, &hb, &["channel", "say", "qt-app", "設計稿看一下", "--file", "design.html", "--json"]).text());
    t.unenv("KIT_TAB");
    let sh = oj(t, kc, &["channel", "show", "qt-app", "--json"]);
    let fm = jp(sh.text())["messages"].arr().last().cloned().unwrap_or(J::Bad);
    let lo = log(t);
    t.check(
        "channel say --file: each member (not itself) gets it over hc put, the sentence says where it landed; show --json files",
        js["sent"] == J::Bool(true)
            && lo.first().map(String::as_str) == Some(&*format!("put t9 {}", cw.join("design.html").display()))
            && lo.get(1).is_some_and(|x| x.ends_with(&format!("t9 [#qt-app] dev 問：設計稿看一下（附檔：/in/t9/design.html）（回：kit channel reply qt-app {} '…'）", js["id"].n())))
            && lo.len() == 2
            && fm["files"].len() == 1
            && fm["files"][0]["name"].s() == "design.html",
        &[&sh, &lo.join("\n")],
    );
    t.env("KIT_TAB", "t9");
    let o = oj(t, kc, &["task", "new", "做指紋登入", "--channel", "qt-app", "--from-msg", "5", "--json"]);
    t.unenv("KIT_TAB");
    let j = jp(o.text());
    t.check(
        "task new --channel --from-msg: the message quoted first, the channel says 開成任務 #N",
        j["thread"][1]["text"].s() == "「沒人回的」（#qt-app 的訊息 #5，使用者 說的）" && t.read(&qa).ends_with(&format!("\treply\tt7f\tt9\t開成任務 #{}\t5\n", j["id"].n())),
        &[&o],
    );
    // ---------- office report: the supervisor's morning report kept in kit; office say --tab: the tab it was said from in the card's tabs (kit 0.32.0, kit api 1.46) ----------
    let ra = At { cwd: &cw, conf: &conf };
    let j0 = jp(oj(t, ra, &["office", "report", "--json"]).text());
    let rep = of.join("rep.txt");
    t.w(&rep, "早報\r\n昨天做完 3 件  \n\n");
    let rp = rep.to_string_lossy().into_owned();
    t.env("HC_TERMINAL_ID", "t3");
    let r1 = ok(t, ra, &["office", "report", "--file", &rp]).rc;
    t.unenv("HC_TERMINAL_ID");
    let j1 = jp(oj(t, ra, &["office", "report", "--json"]).text());
    let o1 = ok(t, ra, &["office", "report"]);
    let r2 = ok(t, ra, &["office", "report", "x", "--file", &rp]).rc;
    t.check(
        "office report: none yet all null; --file kept (trailing spaces, CR, blank lines off), --json text agent tab; read prints it; words and --file: usage",
        j0["text"].is_null() && j0["at"].is_null() && r1 == 0 && j1["text"].s() == "早報\n昨天做完 3 件" && j1["agent"].s() == "boss" && j1["tab"].s() == "t3" && matches!(j1["at"], J::Num(x) if x > 1e12) && o1.has("早報\n昨天做完 3 件") && r2 != 0,
        &[&o1, &r1, &r2],
    );
    let o = oj(t, ra, &["office", "say", "--tab", "t7", "這格的事開成任務", "--json"]);
    let id = jp(o.text())["id"].n().to_string();
    let c = jp(oj(t, ra, &["task", "show", &id, "--json"]).text());
    let r3 = ok(t, ra, &["office", "say", "--tab", "a b", "x"]).rc;
    t.check(
        "office say --tab: from in the JSON, the tab and its agent in the card (a from line), the state still new; a bad tab: usage",
        jp(o.text())["from"].s() == "t7" && c["tabs"] == jp(r#"["t7"]"#) && c["agents"] == jp(r#"["dev"]"#) && c["state"].s() == "new" && t.read(&f(&td, &id)).contains("\tfrom\tdev\tt7\t\t") && r3 != 0,
        &[&o, &r3],
    );
    // ---------- your channel question: delivered or not kept (to the supervisor at once when the lead did not get it); this tab's stopcheck lists it until answered (kit 0.32.0, kit api 1.46) ----------
    let dcc = of.join("deliver/conf");
    t.w(&dcc.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&dcc.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    t.w(&dcc.join("office.conf"), "channel.qt.lead=dev\nchannel.qt2.lead=nobody\n");
    let da = At { cwd: &cw, conf: &dcc };
    t.w(&lg, "");
    let j1 = jp(ojh(t, da, &hb, &["channel", "say", "qt2", "沒人管的?", "--json"]).text());
    let o1 = okh(t, da, &hb, &["channel", "say", "qt2", "再問"]);
    let j2 = jp(ojh(t, da, &hb, &["channel", "say", "qt", "有人嗎", "--for", "t9", "--json"]).text());
    let m = jp(oj(t, da, &["channel", "show", "qt2", "--json"]).text())["messages"].clone();
    let q = jp(oj(t, da, &["channel", "show", "qt", "--json"]).text());
    let lo = log(t);
    t.check(
        "channel say from you: delivered kept; the lead has no tab: to the supervisor at once; show --json: delivered, for, lead_tab",
        j1["sent"] == J::Bool(false)
            && j1["delivered"]["to"].s() == "boss"
            && j1["delivered"]["tab"].s() == "t3"
            && j1["delivered"]["state"].s() == "sent"
            && o1.has("記在 #qt2（訊息 #2），負責的是 nobody，沒送到，改送主管 boss（t3）")
            && j2["sent"] == J::Bool(true)
            && j2["delivered"]["tab"].s() == "t7"
            && m[0].keys() == ["id", "from", "tab", "at", "text", "reply_to", "answered", "files", "delivered", "for"]
            && m[0]["delivered"]["state"].s() == "sent"
            && m[0]["for"].is_null()
            && q["lead_tab"].s() == "t7"
            && q["messages"][0]["for"].s() == "t9"
            && lo.iter().filter(|x| x.contains("chan:qt2:1 t3 [#qt2] 站長問：沒人管的?（負責的 nobody 沒收到")).count() == 1
            && lo.iter().filter(|x| x.contains("t7 [#qt] 使用者（代 t9） 問：有人嗎")).count() == 1,
        &[&o1, &lo.join("\n")],
    );
    t.env("HC_TERMINAL_ID", "t3");
    let s1 = jp(oj(t, da, &["task", "stopcheck", "--json"]).text());
    t.env("HC_TERMINAL_ID", "t7");
    let o2 = ok(t, da, &["task", "stopcheck"]);
    ok(t, da, &["channel", "reply", "qt", "1", "有"]);
    let o3 = ok(t, da, &["task", "stopcheck"]);
    t.unenv("HC_TERMINAL_ID");
    let sl: Vec<String> = s1["left"].arr().iter().map(|x| format!("{}:{}", psj(&J::Arr(vec![x.clone()]), &["kind", "channel", "msg"]), pv(&J::Bool(x["id"].is_null())))).collect();
    t.check(
        "task stopcheck: your channel questions sent to this tab, not answered yet; answered: off",
        sl.join(",") == "chan:qt2:1:True,chan:qt2:2:True" && o2.text() == "頻道 #qt 站長問的還沒回（訊息 #1）：有人嗎（回：kit channel reply qt 1 '…'）" && o3.text().is_empty(),
        &[&o2, &o3],
    );
    // ---------- office metrics: yesterday's numbers measured once into office-metrics.tsv (kit 0.32.3, kit api 1.52) ----------
    let mc = of.join("mx/conf");
    let (mb, y) = midnight();
    let yd = kit_rs::sh::date_at(mb - 86400 + 43200, "+%Y-%m-%d").unwrap_or_default().trim().to_string();
    t.w(&mc.join("tabs/t2/tab.tsv"), "agent\tdev\n");
    t.w(&mc.join("office.conf"), "machine=mac\n");
    t.w(&mc.join("notes/tasks/1.tsv"), format!("{y}\tnew\tdev\tt2\t做 A\tapp\n{}\treply\tdev\tt2\t我先做畫面\t\n{}\tact\tdev\tt2\t等 CI 綠\t|dev\n", y + 60, y + 90));
    t.w(&mc.join("office-sends.tsv"), format!("{y}\tt2\town\n{y}\tt2\tdeny\n"));
    let ma = At { cwd: &cw, conf: &mc };
    let mo = oj(t, ma, &["office", "metrics", "--json"]);
    let j = jp(mo.text());
    let by = |n: &str| j["metrics"].arr().iter().find(|x| x["name"].s() == n).cloned().unwrap_or(J::Bad);
    let r1 = ok(t, ma, &["office", "metrics", "--days", "0"]).rc;
    ok(t, ma, &["office", "metrics"]);
    let n = flines(&mc.join("office-metrics.tsv")).len();
    t.check(
        "office metrics: yesterday measured once (8 rows), send own/all, split talked after, an action that says 等 without --wait: missed by its agent; --days 0: usage",
        j["date"].s() == yd && psj(&j["metrics"], &["name"]) == "commit,send,split,flow,wait,ci" && num(&by("send")["pct"], 50) && num(&by("split")["pct"], 100) && num(&by("wait")["pct"], 0) && by("wait")["miss"][0]["who"].s() == "dev" && r1 != 0 && n == 8,
        &[&mo, &n],
    );
    // ---------- the office's goal numbers: a goal card over the max, closed by kit 2 hours back under; metrics shows them (kit 0.32.14, kit api 1.59; #79) ----------
    let gl = of.join("goals");
    let gc = gl.join("conf");
    td = gc.join("notes/tasks");
    let g0: i64 = 1796692079;
    t.w(&gc.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&gc.join("office.conf"), format!("machine=gm\ngoals=gm:{}/goals.json\ngoal.merge_min=30 dev 合併到上線中位數（分）\ngoal.gone=5 dev 沒量到的\n", gl.display()));
    t.w(&gl.join("goals.json"), format!("{{\"merge_min\": 59.9, \"gone\": null, \"at\": {g0}}}\n"));
    let ga = At { cwd: &cw, conf: &gc };
    t.env("KIT_NOW", g0.to_string());
    let p1 = ok(t, ga, &["office", "patrol"]);
    let m1 = jp(oj(t, ga, &["office", "metrics", "--json"]).text());
    t.w(&gl.join("goals.json"), format!("{{\"merge_min\": 12.5, \"at\": {}}}\n", g0 + 600));
    t.env("KIT_NOW", (g0 + 600).to_string());
    ok(t, ga, &["office", "patrol"]);
    t.env("KIT_NOW", (g0 + 7000).to_string());
    ok(t, ga, &["office", "patrol"]);
    let l1 = ln(&lines_of(&f(&td, "1")), -1, 1);
    t.env("KIT_NOW", (g0 + 7800).to_string());
    let p2 = ok(t, ga, &["office", "patrol"]);
    let c1 = lines_of(&f(&td, "1"));
    let m2 = jp(oj(t, ga, &["office", "metrics", "--json"]).text());
    t.unenv("KIT_NOW");
    let l2 = c1.last().cloned().unwrap_or_default();
    let g = |i: usize| l2.get(i).cloned().unwrap_or_default();
    t.check(
        "goals: over the max: a goal card for its owner; metrics --json goals (null: not measured); 2 hours back under: kit marks it done with its --proof",
        p1.has("目標超標：合併到上線中位數（分） 59.9（上限 30）→ 開了任務 #1，負責 dev")
            && ln(&c1, 1, 4) == "優先"
            && ln(&c1, 1, 5) == "level"
            && ln(&c1, 2, 5) == "goalcard"
            && m1["goals"].arr().iter().map(|x| format!("{}={}", pv(&x["key"]), psj(&J::Arr(vec![x.clone()]), &["value", "max", "ok", "owner", "card", "at"]).replace(':', "/"))).collect::<Vec<_>>().join(",") == format!("merge_min=59.9/30/False/dev/1/{g0}000,gone=/5//dev//{g0}000")
            && l1 != "done"
            && g(1) == "done"
            && g(6).starts_with("合併到上線中位數（分） 從 ")
            && g(6).contains(" 起 ≤ 30（現在 12.5；")
            && p2.has("任務 #1 做完了")
            && m2["goals"][0]["card"].is_null()
            && m2["goals"][0]["ok"] == J::Bool(true),
        &[&p1, &p2],
    );
}
