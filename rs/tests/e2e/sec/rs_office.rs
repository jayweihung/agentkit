//! kit-rs's kit office say, report, metrics, kit channel set, join, leave, say, kit tab show, rm, bind, resume, keep, kit agents, kit
//! agent (tests/sh/rs-office.sh; #291): the very bytes bash leaves. Each step from the state the one before left, at a fixed time
//! (KIT_RS_NOW) in one of three time zones, a fake hc that logs what it is asked: its stdout, stderr, exit code, hc's log and what it
//! changed in the state folder (each file's sha256) against bash's, kept in tests/gold/rs-office/Linux.txt (#357; @NAME@: this
//! run's folder, kit's, the machine's name, the user, kit's version). Each step through unix/kit, as the old section's kit-rs side
//! (kit-rs's exit codes logged by a wrapper: two steps it leaves to bash, a report's text with a NUL or a wide space at a line's
//! end, rs-todo report-odd). Then what kit-rs's own say. Where there is bash's gold for (Linux).
use crate::ctx::Ctx;
use std::path::Path;
#[path = "../rs_gold.rs"]
mod g;
#[path = "../rsrun.rs"]
mod rsrun;
use rsrun::*;

const HC: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue"; exit 0;; esac
case "$1 $2" in
    "get t7"|"get t8") echo '{"pid": 41, "foreground": {"name": "claude", "pid": 42}, "cwd": "/w", "status": "idle"}'; exit 0;;
    "get tb") echo '{"pid": 43, "status": "working"}'; exit 0;;
    "get ts4"|"get ts5") echo '{"foreground": {"name": "-zsh", "argv": ["/bin/zsh", "-li"]}, "argv": ["/bin/zsh", "kit", "open", "claude", "--", "--resume", "from-argv-1"]}'; exit 0;;
    "get ts7") echo '{"foreground": {"name": "claude"}}'; exit 0;;
    get*) exit 3;;
    "put t8") echo '{"ok": true, "path": "/remote/inbox/a.txt"}'; exit 0;;
    "put "*) exit 1;;
    "send --json"*) case "$*" in *" t9 "*) echo 'error' >&2; exit 1;; esac; echo '{"queued":true}'; exit 0;;
    "exec "*) echo 'hc: not connected' >&2; exit 5;;
esac
exit 0
"##;

// ---------- the steps: "ENV;ENV|ARGS" (NOTAB: no tab; CONF=k=v: office.conf's k= that from this step on; DAY=N: N days later; RM=f,
// MKDIR=d: in the state folder before it; APPR=1: an approvals: line; CLAUDE=1: under a Claude; every ENV also in the environment) ----------
const STEPS: &[&str] = &[
    r#"KIT_TAB=t7|office|say|請幫我看 X"#,
    r#"KIT_TAB=t7|office|say|請幫我看 X"#,
    r#"NOTAB|office|say|站長說的事|--by-owner|--json"#,
    r#"KIT_TAB=t7|office|say|從格子開的|--tab|t8|--channel|ops"#,
    r#"KIT_TAB=t7|office|say|從格子開的|--tab|t8|--channel|ops|--json"#,
    r#"KIT_TAB=t7|office|say|同一句話|--tab|t8"#,
    r#"KIT_TAB=t7|office|say|遠端格開的。|--tab|home/t5|--json"#,
    r#"KIT_TAB=t7|office|say|x|--channel|Bad"#,
    r#"KIT_TAB=t7|office|say|x|--tab|.bad|--json"#,
    r#"KIT_TAB=t7|office|say"#,
    r#"KIT_TAB=t7|office|say|--json"#,
    r#"KIT_TAB=t7|office|say|   "#,
    r#"KIT_TAB=t7|office|say|{LONG}"#,
    r#"KIT_TAB=t7|office|say|--|-開頭的話"#,
    r#"KIT_TAB=t7|office|say|x|--frob"#,
    r#"KIT_TAB=t7|office|say|x|--tab"#,
    r#"KIT_TAB=t8;CONF=boss=nobody|office|say|沒有主管格"#,
    r#"KIT_TAB=t8;CONF=boss=Bad!|office|say|壞的主管名|--json"#,
    r#"KIT_TAB=t8;CONF=boss=boss9|office|say|主管格送不到？"#,
    r#"KIT_TAB=t7|office|report"#,
    r#"KIT_TAB=t7|office|report|--json"#,
    r#"KIT_TAB=t7|office|report|今天的早報  |第二段"#,
    r#"KIT_TAB=t7|office|report|--file|rep.txt"#,
    r#"KIT_TAB=t7|office|report"#,
    r#"NOTAB|office|report|--json"#,
    r#"KIT_TAB=t8|office|report|--file|rep.txt|--json"#,
    r#"KIT_TAB=t7|office|report|--file|nofile"#,
    r#"KIT_TAB=t7|office|report|--file|rep.txt|more"#,
    r#"KIT_TAB=t7|office|report|--file|blank.txt"#,
    r#"KIT_TAB=t7|office|report|--file|big.txt|--json"#,
    r#"KIT_TAB=t7|office|report|--file|nul.txt"#,
    r#"KIT_TAB=t7|office|report|--file|wide.txt"#,
    r#"KIT_TAB=t7|office|report|--file"#,
    r#"KIT_TAB=t7|office|report|--|-早報"#,
    r#"KIT_TAB=t7|office|report|--x"#,
    r#"NOTAB|office|metrics"#,
    r#"NOTAB|office|metrics|--json"#,
    r#"NOTAB|office|metrics|--days|1"#,
    r#"NOTAB|office|metrics|--days|365|--json"#,
    r#"NOTAB|office|metrics|--days|0"#,
    r#"NOTAB|office|metrics|--days|366"#,
    r#"NOTAB|office|metrics|--days|07|--json"#,
    r#"NOTAB|office|metrics|--days"#,
    r#"NOTAB|office|metrics|x"#,
    r#"NOTAB|office|metrics|--raw"#,
    r#"NOTAB|office|metrics|--raw|--json"#,
    r#"DAY=1|office|metrics|--json"#,
    r#"DAY=1;KIT_TAB=t7|office|report"#,
    r#"DAY=2;KIT_TAB=t7|office|report|--json"#,
    r#"DAY=2|office|metrics"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|office|say|遠端的卡|--tab|t8|--json"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|rep.txt"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|rep.txt|x"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|nofile"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|office|metrics|--days|3"#,
    r#"CONF=tasks=far1|office|metrics|--raw"#,
    r#"CONF=tasks=far1;KIT_TASKS_HERE=1|office|metrics|--raw"#,
    r#"KIT_TAB=t7|channel|say|ops|問 qa 一件事"#,
    r#"KIT_TAB=t8|channel|say|ops|qa 問 dev"#,
    r#"NOTAB|channel|say|ops|站長問的|--json"#,
    r#"NOTAB|channel|say|lonely|沒人的頻道"#,
    r#"CONF=channel.nolead.agents=ghost|channel|say|nolead|沒格子的負責人|--json"#,
    r#"CONF=channel.nolead.agents=ghost|channel|say|nolead|沒格子的負責人"#,
    r#"KIT_TAB=t8;CONF=channel.nolead.agents=ghost|channel|say|nolead|格子問的"#,
    r#"KIT_TAB=t7|channel|say|herdr|附檔|--file|rep.txt|--file|{T}/files/blank.txt"#,
    r#"KIT_TAB=tb|channel|say|herdr|給 qa 的檔|--file|rep.txt|--json"#,
    r#"KIT_TAB=t7|channel|say|ops|代問|--for|t9|--json"#,
    r#"KIT_TAB=t7|channel|say|ops|代問|--for|home/t5"#,
    r#"KIT_TAB=t7|channel|say|ops|x|--file|nofile"#,
    r#"KIT_TAB=t7|channel|say|ops|x|--file"#,
    r#"KIT_TAB=t7|channel|say|ops|x|--for|.bad|--json"#,
    r#"KIT_TAB=t7|channel|say|ops"#,
    r#"KIT_TAB=t7|channel|say|ops|   "#,
    r#"KIT_TAB=t7|channel|say|Bad|x"#,
    r#"KIT_TAB=t7|channel|say|ops|--|-x 開頭|--json"#,
    r#"KIT_TAB=t7|channel|say|ops|x|--frob"#,
    r#"KIT_TAB=t7|channel|say|ops|{LONG2}"#,
    r#"KIT_TAB=t9|channel|say|lonely|送不到的負責人"#,
    r#"KIT_TAB=t7;CONF=tasks=far1|channel|say|ops|遠端的頻道|--file|rep.txt"#,
    r#"NOTAB|channel|set|newch|--repo|r1|--repo|r2|--agent|dev|--agent|qa|--agent|dev"#,
    r#"NOTAB|channel|set|newch|--lead|qa|--json"#,
    r#"NOTAB|channel|set|newch|--lead|t8"#,
    r#"NOTAB|channel|set|newch"#,
    r#"NOTAB|channel|set|newch|--repo|Bad"#,
    r#"NOTAB|channel|set|newch|--agent|.x|--json"#,
    r#"NOTAB|channel|set|newch|--lead"#,
    r#"NOTAB|channel|set|Bad"#,
    r#"NOTAB|channel|set"#,
    r#"NOTAB|channel|set|a|b"#,
    r#"NOTAB|channel|set|ops|--lead|home/t5|--json"#,
    r#"NOTAB|channel|set|crlf|--agent|qa"#,
    r#"NOTAB|channel|set|ops|--|x"#,
    r#"NOTAB|channel|join|ops|--agent|t9|--agent|dev"#,
    r#"NOTAB|channel|join|ops"#,
    r#"NOTAB|channel|join|newch2|--agent|qa|--json"#,
    r#"NOTAB|channel|leave|ops|--agent|dev"#,
    r#"NOTAB|channel|leave|nosuch|--agent|qa"#,
    r#"NOTAB|channel|leave|ops|--agent|qa|--agent|t9|--json"#,
    r#"CONF=tasks=far1|channel|join|ops|--agent|qa"#,
    r#"NOTAB|tab|show|ts1|--json"#,
    r#"NOTAB|tab|show|ts2|--json"#,
    r#"NOTAB|tab|show|ts3|--json"#,
    r#"NOTAB|tab|show|nosuch|--json"#,
    r#"NOTAB|tab|show|ts1"#,
    r#"NOTAB|tab|show|--json"#,
    r#"NOTAB|tab|show|.bad|--json"#,
    r#"RM=machine.yaml|tab|show|ts1|--json"#,
    r#"NOTAB|agents|--json"#,
    r#"NOTAB|agents"#,
    r#"NOTAB|agents|--json|x"#,
    r#"NOTAB|agents|--open|--json"#,
    r#"RM=machine.yaml|agents|--json"#,
    r#"NOTAB|agent|gerrit|add|skill|s1"#,
    r#"NOTAB|agent|gerrit|add|skill|s1"#,
    r#"NOTAB|agent|gerrit|rm|rule|gerrit-flow"#,
    r#"NOTAB|agent|gerrit|rm|rule|gerrit-flow"#,
    r#"NOTAB|agent|gerrit|rm|mcp|m1"#,
    r#"NOTAB|agent|gerrit|add|mcp|nope"#,
    r#"NOTAB|agent|gerrit|add|tool|x"#,
    r#"NOTAB|agent|gerrit|frob|skill|s1"#,
    r#"NOTAB|agent|gerrit|add|skill"#,
    r#"NOTAB|agent|nobody|add|skill|s1"#,
    r#"NOTAB|agent|nobody|add|skill|a\b"#,
    r#"NOTAB|agent|blocky|rm|skill|s2"#,
    r#"NOTAB|agent|crlf|add|rule|security"#,
    r#"NOTAB|agent|nofm|add|rule|security"#,
    r#"NOTAB|agent|badfm|add|rule|security"#,
    r#"NOTAB|agent|plain1|rm|plugin|pg"#,
    r#"AGENTKIT_SOURCES={P}/src|agent|plain1|add|skill|s1"#,
    r#"APPR=1|agent|blocky|add|rule|security"#,
    r#"KIT_LOCK_WAIT=0;MKDIR=sync.lock|agent|gerrit|add|skill|s2"#,
    r#"NOTAB|agents|--json"#,
    r#"NOTAB|agent|plain1|delete"#,
    r#"NOTAB|agent|gerrit|delete"#,
    r#"NOTAB|agent|Bad|delete"#,
    r#"NOTAB|agent|nobody|delete"#,
    r#"NOTAB|agent|x|y|z|w|v"#,
    r#"NOTAB|agents|--json"#,
    r#"NOTAB|tab|show|ts1"#,
    r#"QUIET=1|tab|show|ts1"#,
    r#"NOTAB|tab|show|ts3"#,
    r#"NOTAB|tab|show|nosuch"#,
    r#"NOTAB|tab|show"#,
    r#"NOTAB|tab|show|.bad"#,
    r#"NOTAB|tab|show|a|b|--json"#,
    r#"RM=machine.yaml|tab|rm|ts3"#,
    r#"NOTAB|tab|rm|--json"#,
    r#"NOTAB|tab|rm|ts3|nosuch|ts3"#,
    r#"NOTAB|tab|rm|-x"#,
    r#"KIT_TAB=ts1|tab|bind|gerrit"#,
    r#"NOTAB|tab|bind|blocky|--tab|ts9"#,
    r#"NOTAB|tab|bind|nope|--tab|ts9"#,
    r#"NOTAB|tab|bind|Bad|--tab|ts9"#,
    r#"NOTAB|tab|bind|gerrit"#,
    r#"NOTAB|tab|bind|gerrit|--tab"#,
    r#"NOTAB|tab|bind|gerrit|x"#,
    r#"NOTAB|tab|bind"#,
    r#"NOTAB|tab|bind|gerrit|--tab|.bad"#,
    r#"RM=machine.yaml|tab|bind|gerrit|--tab|ts9"#,
    r#"CLAUDE=1;KIT_TAB=ts8|tab|bind|gerrit"#,
    r#"NOTAB|tab|resume|ts4"#,
    r#"NOTAB|tab|resume|ts5|--json"#,
    r#"NOTAB|tab|resume|ts1|--json"#,
    r#"NOTAB|tab|resume|ts2|--json"#,
    r#"NOTAB|tab|resume|ts6|--json"#,
    r#"NOTAB|tab|resume|ts7"#,
    r#"NOTAB|tab|resume|nosuch|--json"#,
    r#"NOTAB|tab|resume|home/t5|--json"#,
    r#"NOTAB|tab|resume"#,
    r#"NOTAB|tab|resume|a|b"#,
    r#"NOTAB|tab|resume|-x|--json"#,
    r#"HC_TERMINAL_ID=t99|tab|resume|ts4|--json"#,
    r#"NOTAB|tab|keep|ts1|t7|--json"#,
    r#"NOTAB|tab|keep"#,
];

/// gtree D without git's own (the old section's stree), a line each
fn stree(gold: &g::Gold, d: &Path) -> Vec<String> {
    gold.tree(d).lines().filter(|l| !l.split(' ').nth(1).unwrap_or("").split('/').any(|c| c == ".git")).map(String::from).collect()
}
/// diff A B | grep '^[<>]' for two lists in name order with no line twice: each run of lines between two both have, A's (<) then B's (>)
fn diff(a: &[String], b: &[String]) -> String {
    let (mut i, mut j, mut o) = (0, 0, String::new());
    let (mut da, mut db) = (Vec::new(), Vec::new());
    let flush = |o: &mut String, da: &mut Vec<&String>, db: &mut Vec<&String>| {
        for x in da.drain(..) {
            *o += &format!("< {x}\n");
        }
        for x in db.drain(..) {
            *o += &format!("> {x}\n");
        }
    };
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            flush(&mut o, &mut da, &mut db);
            i += 1;
            j += 1;
        } else if j >= b.len() || (i < a.len() && !b[j..].contains(&a[i])) {
            da.push(&a[i]);
            i += 1;
        } else {
            db.push(&b[j]);
            j += 1;
        }
    }
    flush(&mut o, &mut da, &mut db);
    o
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux and macOS only (bash's gold, tests/sh/rs-office.sh)");
    }
    selfcheck();
    assert!(diff(&["a".into(), "b 1".into(), "c".into()], &["a".into(), "b 2".into(), "c".into(), "d".into()]) == "< b 1\n> b 2\n> d\n");
    let td = t.dir();
    let ts = td.display().to_string();
    let base = base(t);
    let Some(mut gold) = g::Gold::load(t, "rs-office") else {
        return t.skip("no bash gold for this OS (tests/gold/rs-office/<uname -s>.txt): the old section ran bash here");
    };
    let rs = t.kit_rs();
    // ---------- the fakes: date at KIT_RS_NOW (any +format, yesterday too), hc that logs (FT: one with the tiers, #305) ----------
    let (f, ft) = (td.join("ofake"), td.join("ofake-t"));
    fake_date(t, &f);
    script(t, &f.join("hc"), HC);
    script(t, &ft.join("hc"), &HC.replace(r#"echo "usage: --ttl --queue""#, r#"echo "usage: --ttl --queue --digest --now""#));
    let fpath = format!("{}:{}", f.display(), base["PATH"]);
    let rsx_f = td.join("rs-exit");
    script(t, &f.join("kit-rs"), &format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1 $2\" >> \"{}\"\nexit $s\n", rs.display(), rsx_f.display()));
    t.w(&rsx_f, "");
    let kr = f.join("kit-rs").display().to_string();

    // ---------- the state: cards (a split meeting and a dropped action yesterday), tabs (the supervisor's), channels, numbers ----------
    let y0 = B0 - 86400;
    let s = |n: i64| n.to_string();
    let card = |rows: &[&[&str]]| rows.iter().map(|r| tl(r)).collect::<String>();
    let s0 = td.join("ostate0");
    let tdd = s0.join("notes/tasks");
    let files = td.join("files");
    for d in [&tdd, &files] {
        std::fs::create_dir_all(d).unwrap();
    }
    for (n, a) in [("t7", "dev"), ("t8", "qa"), ("tb", "boss"), ("t9", "boss9")] {
        t.w(&s0.join(format!("tabs/{n}/tab.tsv")), format!("agent\t{a}\n"));
    }
    t.w(
        &s0.join("office.conf"),
        "machine=rsm\nboss=boss\nchannel.ops.repos=x,files\nchannel.ops.agents=dev,qa\nchannel.herdr.lead=qa\nchannel.herdr.agents=dev,rsm2/t3\nchannel.crlf.agents=dev\r\nchannel.crlf.repos=a\r\ngoal.build_min=20 dev 建置分鐘\ngoal.red=5 qa 紅燈數\ngoal.none=3 qa 沒量的\n",
    );
    t.w(&s0.join("notes/channels/ops.tsv"), card(&[&[&s(B0 - 100), "say", "dev", "t7", "舊問題", ""], &[&s(B0 - 90), "reply", "qa", "t8", "回了", "1"], &[&s(B0 - 80), "deliver", "dev", "t7", "sent", "1"]]));
    t.w(
        &tdd.join("1.tsv"),
        card(&[
            &[&s(y0), "new", "dev", "t7", "分工的卡", "ops"],
            &[&s(y0 + 1), "take", "dev", "t7", "", ""],
            &[&s(y0 + 2), "meet", "", "t7", "分工", "qa,dev"],
            &[&s(y0 + 3), "reply", "qa", "t8", "我做 A", ""],
            &[&s(y0 + 4), "meet", "", "t7", "分工", "qa"],
            &[&s(y0 + 5), "meetend", "", "", "好", "2"],
            &[&s(y0 + 6), "reply", "qa", "t8", "晚了", ""],
            &[&s(y0 + 7), "act", "dev", "t7", "第一件", "|"],
            &[&s(y0 + 8), "act", "dev", "t7", "第二件", "|"],
            &[&s(y0 + 9), "actdone", "dev", "t7", "第二件", "2", "不做：跟 #2 重複"],
            &[&s(y0 + 10), "actdone", "", "t8", "", "9", "不做：沒有這件"],
            &[&s(y0 + 11), "act", "", "", "巡邏：x", "|"],
        ]),
    );
    t.w(&tdd.join("2.tsv"), card(&[&[&s(y0 + 20), "new", "", "", "同一句話", ""], &[&s(y0 + 21), "from", "", "t8", "", ""], &[&s(y0 + 22), "meet", "", "t8", "分工", "dev"], &[&s(y0 + 23), "act", "", "t7", "回了", "|"]]));
    t.w(&tdd.join("3.tsv"), card(&[&[&s(B0 - 900), "new", "", "", "收了的卡", ""], &[&s(B0 - 800), "done", "", "", "x", ""]]));
    t.w(&tdd.join("4.tsv"), "");
    // the numbers kept (kit office metrics): days before, machines, one not reached; the goal numbers read
    let mut m: String = [("2026-12-01", "80"), ("2026-12-02", "95")].iter().map(|(d, n)| tl(&[d, "commit", n, "100", n, "dev×3,qa×2"])).collect();
    m += &card(&[
        &["2026-12-02", "commit@rsm", "5", "10", "50", ""],
        &["2026-12-02", "commit@far2", "-", "-", "-", "沒量到"],
        &["2026-12-02", "send", "9", "10", "90", ""],
        &["2026-12-02", "send@far2", "-", "-", "-", "x"],
        &["2026-12-02", "split", "x", "0", "0", ""],
        &["2026-12-03", "short", "1", "2"],
    ]);
    t.w(&s0.join("office-metrics.tsv"), m);
    t.w(&s0.join("office-goals.tsv"), format!("at\t{}\t{}\nbuild_min\t30\t\t7\nred\t2\t{}\t\n", B0 - 600, B0 - 700, B0 - 3000));
    // a channel repo here with commits yesterday
    let x = t.home().join("src/x");
    std::fs::create_dir_all(&x).unwrap();
    exec("git", &["init", "-q"], &x, &base, None);
    let date = format!("@{} +0800", y0 + 60);
    let ge = set(&base, &[("GIT_COMMITTER_DATE", &date), ("GIT_AUTHOR_DATE", &date)]);
    for msg in ["A\n\nTask: 1", "B\n\nHerdr: rsm/t7", "C\n\nTask: #2 \nHerdr: rsm/t8"] {
        exec("git", &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", msg], &x, &ge, None);
    }
    t.w(&files.join("rep.txt"), "早報第一行   \n\n第二行\t\n\n\n");
    t.w(&files.join("blank.txt"), "  \n\t\n");
    t.w(&files.join("big.txt"), "x".repeat(16001));
    t.w(&files.join("nul.txt"), b"a\0b\n");
    t.w(&files.join("wide.txt"), "行尾全形空白\u{3000}\n");
    let (long, long2) = ("很長的一段話，".repeat(40), "很長的一段話，".repeat(90));
    // (kit tab show, kit agents, kit agent: two sources in the state folder (one a git repo with a new and a changed agent), tabs with
    // items, folders with .agentkit (one placed with an agent the sources have, one only kit's copy has))
    let p = td.join("ostate");
    let ps = p.display().to_string();
    let (tsrc, psrc) = (s0.join("src/team"), s0.join("src/plain"));
    for d in ["src/team/rules", "src/team/skills/s1", "src/team/skills/s2", "src/team/mcp", "src/team/agents", "src/plain/rules", "src/plain/agents", "src/plain/plugins/pg/.claude-plugin", "work/proj/sub", "work/old", "placed"] {
        std::fs::create_dir_all(s0.join(d)).unwrap();
    }
    for r in ["security", "gerrit-flow", "r2"] {
        t.w(&tsrc.join(format!("rules/{r}.md")), format!("{r}\n"));
    }
    t.w(&psrc.join("rules/p1.md"), "plain\n");
    t.w(&psrc.join("plugins/pg/.claude-plugin/plugin.json"), "{}\n");
    let sk = "---\nname: s1\ndescription: d\n---\nx\n";
    t.w(&tsrc.join("skills/s1/SKILL.md"), sk);
    t.w(&tsrc.join("skills/s2/SKILL.md"), sk);
    t.w(&tsrc.join("mcp/m1.yaml"), "name: m1\ncommand: x\n");
    t.w(&tsrc.join("kit.yaml"), "name: team\nrequired:\n  rules: [security]\n  skills: [s2]\n");
    t.w(&tsrc.join("agents/gerrit.md"), "---\nname: gerrit\ndescription: Gerrit \"helper\" \\ x\nrules:  [gerrit-flow, nope]\nskills: [s2]\nmcp:    [m1]\ntools:\n  only: [Read, Grep]\n  deny: [Bash]\n---\nYou are\tthe helper.\n\n");
    t.w(&tsrc.join("agents/blocky.md"), "---\nname: blocky\nskills:\n  - s1\n\n  # the other\n  - s2\n\n# next\nrules: [r2]\n---\nbody\n");
    t.w(&tsrc.join("agents/crlf.md"), "---\r\nname: crlf\r\nrules: [r2]\r\n---\r\nbody\r\n");
    t.w(&tsrc.join("agents/nofm.md"), "no header\n");
    t.w(&tsrc.join("agents/badfm.md"), "---\nname: x\n  bad\n---\n");
    t.git(&tsrc, &["init", "-q"]);
    t.git_commit(&tsrc, "init");
    t.w(&tsrc.join("agents/fresh.md"), "---\nname: fresh\n---\n");
    append(&tsrc.join("agents/crlf.md"), "more\n");
    t.w(&psrc.join("agents/plain1.md"), "---\nname: plain1\ndescription: 平的\nrules: [p1, security]\nplugins: [pg]\n---\n");
    t.w(&s0.join("machine.yaml"), format!("# written by kit\nsources:\n  - {ps}/src/team\n  - {ps}/src/plain\nadded: [skill:s1, rule:r2, rule:p1]\nremoved: [rule:r2]\n"));
    t.w(&s0.join("work/proj/.agentkit"), "agent:gerrit\nskill:s1\nnot:rule:gerrit-flow\nrule:security\nrule:bad name\nskill:s1\r\ntool:claude\n");
    t.w(&s0.join("work/old/.agentkit"), "agent:gone\nplugin:pg\n");
    let placed = kit_rs::list::cksum(format!("{ps}/work/old").as_bytes()).0.to_string();
    t.w(&s0.join(format!("placed/{placed}.md")), "---\nname: gone\nrules: [p1]\nskills: [s9]\n---\n");
    t.w(&s0.join("tabs/ts1/tab.tsv"), format!("tool\tclaude\nagent\tgerrit\ndir\t{ps}/work/proj/sub\nmade\t1796600000\npid\t0\nitem\tskill\ts1\tagent\nitem\trule\tsecurity\t\nitem\tskill\ts2\tyou\nitem\tmcp\tm1\tagent\n"));
    t.w(&s0.join("tabs/ts2/tab.tsv"), format!("tool\tcodex\ndir\t{ps}/work/old\npid\t999999999\nitem\tplugin\tpg\tyou\nitem\t\tx\ty\n"));
    t.w(&s0.join("tabs/ts3/tab.tsv"), "tool\tomp\ndir\t/nonexistent/x\n");
    // (kit tab bind, resume: tabs with a session kept, one without, one hc says still runs Claude; a tab's memory and its agent's; a
    // Claude above kit (a script by that name) whose folder's newest transcript is its conversation)
    t.w(&s0.join("tabs/ts4/tab.tsv"), format!("tool\tclaude\nsession\tabc-1\ndir\t{ps}/work/proj\n"));
    t.w(&s0.join("tabs/ts5/tab.tsv"), format!("tool\tclaude\ndir\t{}\n", t.home().display()));
    t.w(&s0.join("tabs/ts6/tab.tsv"), "tool\tclaude\nsession\tx-6\n");
    t.w(&s0.join("tabs/ts7/tab.tsv"), "tool\tclaude\nsession\ty-7\ndir\t/nonexistent\n");
    t.w(&s0.join("tabs/ts1/memory/a.md"), "tab\n");
    t.w(&s0.join("tabs/ts1/memory/sub/c.md"), "tab2\n");
    t.w(&s0.join("memory/gerrit/a.md"), "agent\n");
    let claude = td.join("fakebin/claude");
    script(t, &claude, "#!/bin/sh\n\"$@\"\n");
    let fdir: String = files.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let ctr = t.home().join(".claude/projects").join(fdir);
    std::fs::create_dir_all(&ctr).unwrap();

    // ---------- the steps ----------
    gold.subs.insert(0, ("PLACED".into(), placed.clone())); // (a placed agent's file: its folder's cksum, in this run's T)
    let steps: Vec<String> = STEPS.iter().map(|x| x.replace("{LONG2}", &long2).replace("{LONG}", &long).replace("{T}", &ts).replace("{P}", &ps)).collect();
    let (sr, hcr) = (td.join("osr"), td.join("hc.r"));
    g::cp_r(&s0, &sr);
    let mut was = stree(&gold, &sr);
    let (mut nd, mut diffs) = (0, String::new());
    let ukit = unix_kit(t);
    for (k, st) in steps.iter().enumerate() {
        let i = k + 1;
        let mut a: Vec<&str> = st.split('|').collect();
        let e = a.remove(0);
        let ev: Vec<&str> = if e == "NOTAB" { Vec::new() } else { e.split(';').collect() };
        let mut now = B0 + 1000 + i as i64 * 37;
        let mut cl = false;
        // the step on a copy of the state at P, through unix/kit (kit-rs: the wrapper)
        let run1 = |now: i64, cl: bool| -> Ran {
            g::rm_rf(&p);
            g::cp_r(&sr, &p);
            std::fs::write(&hcr, "").unwrap();
            for x in &ev {
                if let Some(r) = x.strip_prefix("RM=") {
                    g::rm_rf(&p.join(r));
                } else if let Some(d) = x.strip_prefix("MKDIR=") {
                    std::fs::create_dir_all(p.join(d)).unwrap();
                } else if x.starts_with("APPR=") {
                    append(&p.join("machine.yaml"), format!("approvals: {ts}/appr\n"));
                } else if let Some(c) = x.strip_prefix("CONF=") {
                    let k = format!("{}=", c.split('=').next().unwrap());
                    let oc = rd(&p.join("office.conf"));
                    let mut n: String = text_lines(&oc).filter(|l| !l.starts_with(&k)).map(|l| format!("{l}\n")).collect();
                    n += &format!("{c}\n");
                    std::fs::write(p.join("office.conf"), n).unwrap();
                }
            }
            let mut env = base.clone();
            env.remove("KIT_TAB");
            env.remove("HC_TERMINAL_ID");
            for x in &ev {
                if let Some((k, v)) = x.split_once('=') {
                    env.insert(k.into(), v.into());
                }
            }
            let env = set(&env, &[("AGENTKIT_CONFIG", &ps), ("HCLOG", &hcr.display().to_string()), ("KIT_RS_NOW", &now.to_string()), ("TZ", ZS[i % 3]), ("PATH", &fpath), ("KIT_RS", &kr)]);
            let mut v = vec![ukit.as_str()];
            v.extend_from_slice(&a);
            if cl {
                exec(&claude, &v, &files, &env, None) // (under a Claude: a script by that name)
            } else {
                exec(&ukit, &a, &files, &env, None)
            }
        };
        for x in &ev {
            if let Some(d) = x.strip_prefix("DAY=") {
                now += d.parse::<i64>().unwrap() * 86400;
            } else if x.starts_with("CLAUDE=") {
                cl = true;
                t.w(&ctr.join("sess-1.jsonl"), "");
            }
        }
        let k0 = rd(&rsx_f).lines().count();
        let r = run1(now, cl);
        for x in &ev {
            if let Some(d) = x.strip_prefix("MKDIR=") {
                let _ = std::fs::remove_dir(p.join(d)); // (not left for the next steps)
            }
        }
        if !rd(&rsx_f).lines().skip(k0).any(|l| l.split(' ').nth(1) == Some(a[0])) {
            t.say(&format!("  step {i} ({st}): not kit-rs's"));
        }
        let hc: String = text_lines(&rd(&hcr)).filter(|l| *l != "send --help").map(|l| format!("{l}\n")).collect();
        let now_t = stree(&gold, &p);
        let mut side = b"== o\n".to_vec();
        for (h, x) in [("", &r.out), ("== e\n", &r.err)] {
            side.extend_from_slice(h.as_bytes());
            side.extend_from_slice(x);
        }
        side.extend_from_slice(format!("== c\n{}\n== hc\n{hc}== state\n{}", r.rc, diff(&was, &now_t)).as_bytes());
        let cmp = |x: &[u8]| -> Vec<u8> {
            let mut x: Vec<u8> = x.iter().copied().filter(|&c| c != 0).collect();
            while x.last() == Some(&b'\n') {
                x.pop();
            }
            x
        };
        let gb = gold.next("step");
        if cmp(&gb) != cmp(&side) {
            nd += 1;
            diffs += &format!("  step {i} differs ({st}): bash | kit-rs\n{}", g::diff(t, &cmp(&gb), &cmp(&side)));
        }
        mv(&p, &sr);
        was = now_t;
    }
    for l in diffs.lines().take(48) {
        t.say(l);
    }
    let rsx = rd(&rsx_f);
    let n3 = grep_c(&rsx, "^3 ");
    t.say(&format!("kit-rs office, channel, tab, agents: {} steps against bash, {nd} differ; kit-rs said 3 to {n3}", STEPS.len()));
    t.check(
        &format!("kit office say, report, metrics, kit channel set, join, leave, say, kit tab show --json, kit agents --json, kit agent: kit-rs the bytes bash leaves (out, err, exit, hc's log, the state; {} steps, {nd} differ)", STEPS.len()),
        nd == 0,
        &[&diffs],
    );
    t.check(
        "kit-rs did them itself (but a report's text bash reads in its own way: NUL, a wide space at a line's end)",
        n3 == 2 && text_lines(&rsx).filter(|l| rx("^[0-9]+ (office (say|report|metrics)|channel (set|join|leave|say)|tab.*|agents .*|agent .*)$", l, true, true)).count() == STEPS.len(),
        &[&rsx],
    );
    let (rep, com, met) = (rd(&sr.join("notes/tasks/report.txt")), sr.join("notes/tasks/commits-2026-12-07.tsv"), rd(&sr.join("office-metrics.tsv")));
    t.check(
        "the morning report: kept, yesterday's commits with a card, the split meetings talked, the dropped actions; metrics measured once a day",
        grep(&rep, "^-早報$") && nonempty(&com) && grep(&rd(&com), "^x	2	3$") && grep(&met, "^2026-12-07	commit	"),
        &[&rep, &rd(&com), &met],
    );
    // (#305) 新的一句話 to the supervisor typed now, on an hc with tiers (bash's queued: the step's hc log compared on one without)
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let hn = td.join("hc.now");
    let e = set(&base, &[("AGENTKIT_CONFIG", &ps), ("HCLOG", &hn.display().to_string()), ("KIT_RS_NOW", &B0.to_string()), ("PATH", &format!("{}:{fpath}", ft.display())), ("KIT_RS", &kr)]);
    exec(&ukit, &["office", "say", "分級"], &files, &set(&e, &[("KIT_TAB", "t7")]), None);
    append(&p.join("office.conf"), "channel.nolead.agents=ghost\n");
    exec(&ukit, &["channel", "say", "nolead", "沒人收"], &files, &e, None);
    exec(&ukit, &["channel", "say", "herdr", "看檔", "--file", "rep.txt"], &files, &set(&e, &[("KIT_TAB", "t7")]), None);
    let hnt = rd(&hn);
    t.check(
        "kit office say by kit-rs: 新的一句話 to the supervisor --now on an hc with tiers; kit channel say: 站長問 --now, a question to a cell queued as it was (#305), its file put there",
        grep(&hnt, "^send --json --now tb .*新的一句話：分級。") && grep(&hnt, "^send --json --now tb .*站長問：沒人收") && grep(&hnt, "^send --json --queue --key chan:herdr:1 t8 .*附檔：/remote/inbox/a.txt") && grep(&hnt, &format!("^put t8 {ts}/files/rep.txt$")),
        &[&hnt],
    );
    // kit tab show --json, kit agents --json by kit-rs (the steps above: the same as bash): what they say
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let e = set(&base, &[("AGENTKIT_CONFIG", &ps), ("PATH", &fpath), ("KIT_RS", &kr)]);
    let xo = exec(&ukit, &["tab", "show", "ts1", "--json"], &files, &e, None).all();
    let yo = exec(&ukit, &["agents", "--json"], &files, &e, None).all();
    t.check(
        "kit tab show --json by kit-rs: an item the account has too, one the folder has (the placed agent's, not the ones taken out, then its own), the account's",
        xo.contains(r#""name": "s1", "from": "agent", "below": "account""#)
            && xo.contains(r#""name": "m1", "from": "agent", "below": "folder""#)
            && xo.contains(&format!(r#""folder": {{"dir": "{ps}/work/proj", "items": [{{"kind": "skill", "name": "s2"}}, {{"kind": "mcp", "name": "m1"}}, {{"kind": "skill", "name": "s1"}}, {{"kind": "rule", "name": "security"}}]}}"#)),
        &[&xo],
    );
    t.check(
        "kit agents --json by kit-rs: each agent's git state (new, changed, none), its lists, its prompt",
        yo.contains(&format!(r#"{{"name": "fresh", "description": "", "source": "team", "path": "{ps}/src/team/agents/fresh.md", "git": "new""#))
            && yo.contains(&format!(r#""path": "{ps}/src/team/agents/crlf.md", "git": "changed""#))
            && yo.contains(r#""rules": ["gerrit-flow", "nope"], "skills": ["s2"], "mcp": ["m1"], "plugins": [], "tools_only": ["Read", "Grep"], "tools_deny": ["Bash"],"#)
            && yo.contains(r#""prompt": "You are\tthe helper."}"#),
        &[&yo],
    );
    // kit tab bind by kit-rs under a Claude (a script by that name): its tool, pid, folder, the conversation (its folder's newest
    // transcript); the tab's memory joins the agent's, the agent's own kept
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    t.w(&ctr.join("sess-1.jsonl"), "");
    exec(&claude, &[&ukit, "tab", "bind", "gerrit"], &files, &set(&e, &[("KIT_TAB", "ts1")]), None);
    let tab = rd(&p.join("tabs/ts1/tab.tsv"));
    t.check(
        "kit tab bind by kit-rs under a Claude: tool, pid, dir, session in tab.tsv; the tab's memory joins the agent's",
        grep_x(&tab, "tool	claude")
            && grep_x(&tab, "session	sess-1")
            && text_lines(&tab).any(|l| l == format!("dir\t{ts}/files"))
            && text_lines(&tab).any(|l| l == format!("memory\t{ps}/memory/gerrit"))
            && grep_x(&rd(&p.join("memory/gerrit/a.md")), "agent")
            && grep_x(&rd(&p.join("memory/gerrit/sub/c.md")), "tab2")
            && grep(rd(&rsx_f).lines().last().unwrap_or(""), "^0 tab bind"),
        &[&tab, &rd(&rsx_f)],
    );
}
