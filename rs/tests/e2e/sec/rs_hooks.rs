//! Claude's status line and hooks by kit-rs (tests/sh/rs-hooks.sh; #291: kit statusline, handoff-hook, subagent-hook, context,
//! note, hold, status --json, codex-guard). Each step through unix/kit with kit-rs (a wrapper that logs its exit code: what it
//! left to bash, 3), under a process named claude, at a fixed time (a fake date, KIT_RS_NOW). Its stdout, stderr, exit code and
//! the whole state folder (the Claude process's pid made P) as a sha256 each, against tests/sh/rs-hooks-gold.txt (kept when bash
//! alone and kit-rs were the same byte for byte); handoff-hook on omp sessions against bash's kept output (tests/gold/rs-hooks).
use crate::ctx::{json, Ctx};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

const B0: u64 = 1796700000;

// the Claude above kit: kit ARGS < $IN, from the state's folder (handoff-hook, context: the status line first, as Claude runs
// it, for the numbers they read; PID: this Claude's pid)
const CLAUDE: &str = r#"#!/bin/sh
cd "$T/wd" || exit 9
echo $$ > "$T/cpid"
case $1 in handoff-hook|context) "$KIT" statusline < "$IN" >/dev/null;; esac
for a in "$@"; do shift; [ "$a" = PID ] && a=$$; set -- "$@" "$a"; done
"$KIT" "$@" < "$IN"
"#;

/// every V in X as TO where neither byte next to it is one of W's (a regex's lookbehind and lookahead, sed's \b)
fn bounded(x: &[u8], v: &[u8], to: &[u8], w: impl Fn(u8) -> bool) -> Vec<u8> {
    let mut o = Vec::with_capacity(x.len());
    let mut i = 0;
    while i < x.len() {
        if !v.is_empty() && x[i..].starts_with(v) && (i == 0 || !w(x[i - 1])) && (i + v.len() >= x.len() || !w(x[i + v.len()])) {
            o.extend_from_slice(to);
            i += v.len();
        } else {
            o.push(x[i]);
            i += 1;
        }
    }
    o
}

/// s/PRE[OK]*"/TO/g (PRE ends with the opening quote)
fn quoted(x: &[u8], pre: &[u8], ok: impl Fn(u8) -> bool, to: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(x.len());
    let mut i = 0;
    while i < x.len() {
        if x[i..].starts_with(pre) {
            let j = i + pre.len() + x[i + pre.len()..].iter().take_while(|&&c| c != b'"' && ok(c)).count();
            if x.get(j) == Some(&b'"') {
                o.extend_from_slice(to);
                i = j + 1;
                continue;
            }
        }
        o.push(x[i]);
        i += 1;
    }
    o
}

/// sed's s/PRE[0-9]*/TO/ (the first on each line)
fn sed_num(x: &[u8], pre: &[u8], to: &[u8]) -> Vec<u8> {
    let ls: Vec<Vec<u8>> = x
        .split(|&c| c == b'\n')
        .map(|l| match l.windows(pre.len()).position(|w| w == pre) {
            Some(p) => {
                let e = p + pre.len() + l[p + pre.len()..].iter().take_while(|c| c.is_ascii_digit()).count();
                [&l[..p], to, &l[e..]].concat()
            }
            None => l.to_vec(),
        })
        .collect();
    ls.join(&b'\n')
}

/// the old section's gh: the bytes' sha256 (12), this run's folder T as "T", this machine's name as "H", status's user, hash
/// and kit and api version as U, X, V
fn gh(x: &[u8], t: &str, kh: &str) -> String {
    let x = replace(x, t.as_bytes(), b"T");
    let x = bounded(&x, kh.as_bytes(), b"H", |c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    let x = quoted(&x, b"\"user\": \"", |_| true, b"\"user\": \"U\"");
    let x = quoted(&x, b"\"hash\": \"", |c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c), b"\"hash\": \"X\"");
    let ls: Vec<Vec<u8>> = x
        .split(|&c| c == b'\n')
        .map(|l| {
            for k in ["kit", "api"] {
                let pre = format!("  \"{k}\": \"");
                if l.len() >= pre.len() + 2 && l.starts_with(pre.as_bytes()) && l.ends_with(b"\",") && l[pre.len()..l.len() - 2].iter().all(|c| c.is_ascii_digit() || *c == b'.') {
                    return format!("  \"{k}\": \"V\",").into_bytes();
                }
            }
            l.to_vec()
        })
        .collect();
    hex(&kit_rs::sha::sha256(&ls.join(&b'\n')))[..12].to_string()
}

/// the old section's sd: the state folder's (each file's path and its gh, in name order)
fn sd(d: &Path, t: &str, kh: &str) -> String {
    let mut o = Vec::new();
    for x in find(d).iter().filter(|x| plain_file(&d.join(x))) {
        o.extend(format!("{x}\n{}\n", gh(&bytes(&d.join(x)), t, kh)).into_bytes());
    }
    gh(&o, t, kh)
}

/// $(...): the text, its new lines at the end gone
fn cs(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches('\n').to_string()
}

/// a line with A and B after it (grep "A.*B", END: "A.*B$")
fn seq(l: &str, a: &str, b: &str, end: bool) -> bool {
    l.find(a).is_some_and(|p| if end { l[p + a.len()..].ends_with(b) } else { l[p + a.len()..].contains(b) })
}

struct H<'a> {
    c: &'a Ctx,
    t: PathBuf,
    f: PathBuf,
    path: String,
    kit: String,
}

impl H<'_> {
    /// ARGV with stdin INPUT, 2>&1, in T: its output, exit code
    fn run2(&self, env: &[String], argv: &[String], input: &[u8]) -> (Vec<u8>, i32) {
        let t = &self.t;
        self.c.w(&t.join(".r2.in"), input);
        let mut a: Vec<String> = vec!["sh".into(), "-c".into(), "\"$@\" 2>&1".into(), "sh".into()];
        a.extend(argv.iter().cloned());
        let rc = run_in(self.c, t, env, &a, Some(&t.join(".r2.in")), &t.join(".r2.o"), &t.join(".r2.e"));
        (bytes(&t.join(".r2.o")), rc)
    }
    /// runh r STEP_N STDIN SETTINGS ARGS : one step in the state folder T/sr: its out (the Claude's pid as P, the folder as S),
    /// err, exit code; the pid in the state's names and lines as P
    fn runh(&self, i: u64, input: &str, st: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let (c, t) = (self.c, &self.t);
        let sr = t.join("sr");
        let sp = s(&sr);
        let set = sr.join("home/.claude/settings.json");
        if st == "-" {
            let _ = std::fs::remove_file(&set);
        } else {
            c.w(&set, format!("{st}\n"));
        }
        c.w(&t.join("in"), input);
        let env: Vec<String> = [
            ("AGENTKIT_CONFIG", sp.clone()),
            ("HOME", format!("{sp}/home")),
            ("AGENTKIT_SOURCES", s(&t.join("srcs"))),
            ("IN", s(&t.join("in"))),
            ("PATH", self.path.clone()),
            ("KIT_RS_NOW", (B0 + 100 * i).to_string()),
            ("HC_TERMINAL_ID", "t7".into()),
            ("KIT_TAB_PARENTS", "0".into()),
            ("KIT_RS", s(&self.f.join("kit-rs"))),
            ("T", s(t)),
            ("KIT", self.kit.clone()),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
        let mut a = vec![s(&self.f.join("claude"))];
        a.extend(args.iter().map(|x| x.to_string()));
        let rc = run_in(c, t, &env, &a, Some(&t.join("in")), &t.join("o.r"), &t.join("e.r"));
        if input.contains("<hc from") {
            std::thread::sleep(std::time::Duration::from_secs(2)); // (card_hc's kit task say: in the background)
        }
        let cp = c.read(&t.join("cpid")).trim().to_string();
        let o = bounded(&bytes(&t.join("o.r")), cp.as_bytes(), b"P", |c| c.is_ascii_alphanumeric() || c == b'_');
        let o = replace(&o, format!("{sp}/").as_bytes(), b"S/");
        let n = sr.join("notes").join(&cp);
        if !cp.is_empty() && n.is_file() {
            let b = bytes(&n);
            let rest = b.iter().position(|&c| c == b'\n').map(|p| &b[p..]).unwrap_or(b"");
            c.w(&sr.join("notes/P"), [b"S", rest].concat());
            let _ = std::fs::remove_file(&n);
        }
        let h = sr.join("notes/history.tsv");
        if h.is_file() {
            let ls: Vec<Vec<u8>> = bytes(&h).split(|&c| c == b'\n').map(|l| {
                let v = format!("\t{cp}\t").into_bytes();
                match l.windows(v.len()).position(|w| w == v.as_slice()) {
                    Some(p) => [&l[..p], b"\tP\t", &l[p + v.len()..]].concat(),
                    None => l.to_vec(),
                }
            }).collect();
            c.w(&h, ls.join(&b'\n'));
        }
        let cx = sr.join("ctx");
        let u = cx.join("claude-usage.json");
        c.w(&cx.join("usage"), if u.is_file() { sed_num(&bytes(&u), b"\"at\": ", b"\"at\": 0") } else { vec![] });
        let _ = std::fs::remove_file(&u);
        for x in ls_a(&cx) {
            let num = |p: &str| x.strip_prefix(p).and_then(|r| r.strip_suffix(".json")).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            if num("claude-") {
                c.w(&cx.join("claude-P"), sed_num(&bytes(&cx.join(&x)), b"\"pid\": ", b"\"pid\": P"));
                let _ = std::fs::remove_file(cx.join(&x));
            } else if num("detail-") {
                let _ = std::fs::rename(cx.join(&x), cx.join("detail-P"));
            }
        }
        (o, bytes(&t.join("e.r")), rc)
    }
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("Claude's status line and hooks by kit-rs through unix/kit: Linux's and macOS'");
    }
    umask022();
    c.env("KIT_RS_AS_BASH", "1"); // (tests/run.sh --one's for rs-hooks: kit-rs as bash's, as the gold was kept)
    let mut g = Gold::new(c, "rs-hooks");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-hooks");
    }
    let t = c.dir();
    let ts = s(&t);
    let kh = c.run("sh", &["-c", "hostname -s 2>/dev/null || uname -n"]).text().trim_end().to_string();
    let f = t.join("hfake");
    let da = if c.run("/bin/date", &["-d", "@0", "+%s"]).rc == 0 { "-d @$KIT_RS_NOW" } else { "-r $KIT_RS_NOW" };
    c.w(&f.join("date"), format!("#!/bin/sh\ncase \"$1\" in +*) [ -n \"$KIT_RS_NOW\" ] && exec /bin/date {da} \"$@\";; esac\nexec /bin/date \"$@\"\n"));
    c.w(&f.join("kit-rs"), format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1\" >> \"{}\"\nexit $s\n", s(&c.kit_rs()), s(&t.join("rs-exit"))));
    c.w(&f.join("claude"), CLAUDE);
    for x in ["date", "kit-rs", "claude"] {
        chmod(&f.join(x), 0o755);
    }
    let _ = std::fs::create_dir_all(t.join("wd"));
    c.w(&t.join("rs-exit"), "");
    let h = H {
        c,
        t: t.clone(),
        f: f.clone(),
        path: format!("{}:{}:{}", s(&f), s(&c.bin()), std::env::var("PATH").unwrap_or_default()),
        kit: s(&c.repo().join("unix/kit")),
    };

    // ---------- the state folder: a card waiting on a sub-agent, a Codex rollout, an omp session ----------
    let s0 = t.join("hstate0");
    let w = |p: &str, x: &str| c.w(&s0.join(p), x);
    for d in ["notes/tasks", "tabs/t7", "ctx", "home/.claude", "notes/pending"] {
        let _ = std::fs::create_dir_all(s0.join(d));
    }
    w("notes/tasks/1.tsv", &format!("{B0}\tnew\tdev\tt7\t卡\therdr\n{}\tact\tdev\tt7\t等子 agent\t|\n{}\twait\tdev\tt7\ton:subagent-a1b2\t1|\n", B0 + 1, B0 + 2));
    let ro = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":1},\"last_token_usage\":{\"total_tokens\":220000},\"model_context_window\":258400}}}\n";
    w("rollout.jsonl", ro);
    w("x/.codex/sessions/rollout-1.jsonl", ro);
    w("home/.omp/agent/sessions/o.jsonl", "{}\n");
    // kit status --json: channels, cards in them, a question, answers, relaunch and compact lists, sources (a clone, a URL)
    let src1 = t.join("src1");
    let _ = std::fs::create_dir_all(&src1);
    let _ = std::fs::create_dir_all(t.join("srcs"));
    c.run("sh", &["-c", "cd \"$1\" && git init -q && GIT_AUTHOR_DATE=\"@1796700000 +0800\" GIT_COMMITTER_DATE=\"@1796700000 +0800\" git -c user.email=a@b -c user.name=a commit -q --allow-empty -m x", "sh", &s(&src1)]);
    w("office.conf", "machine=hm\nboss=boss\nchannel.herdr.repos=kit,herdr\nchannel.herdr.agents=dev,qa\nchannel.ops.lead=t7\nchannel.ops.lead=x\nchannel.a-b.agents=\n");
    w("notes/tasks/2.tsv", &format!("{}\tnew\t\t\t別的頻道\tnew-ch\n{}\tdone\t\t\t好了\t\t測過\n", B0 + 5, B0 + 7));
    w("notes/tasks/3.tsv", &format!("{}\tnew\t\t\t沒頻道\t\n", B0 + 6));
    w("notes/pending/q1", &format!("\n\n\n{B0}\n要你同意：q1\n\n\ndev\n"));
    w("decisions.log", &format!("{}\tq9\t問題\t好\thm\tt7\tdev\t\t\tdesktop\n", B0 + 500));
    w("relaunch.tsv", "home/t3\tclaude\trule\t\nt9\tcodex\t\tskill\t999999\nt8\t\tclaude\tx\n");
    w("compact.tsv", &format!("t7\tsent\t{}\nt8\tdone\t{B0}\nbad\n", B0 + 2000));
    c.w(&src1.join("rules/x.md"), "# x\n");
    w("state.tsv", "held\tskill:y\t1\nother\ta\tb\n");
    w("machine.yaml", &format!("sources:\n  - {}\n  - https://u:p@example.com/x/lib.git\nadded: []\n", s(&src1)));
    // sub-agents' transcripts (SubagentStop's agent_transcript_path): one waiting for its background command (paused), one that
    // handed back with a command still running (done), one whose command's notice came (done)
    let tr = t.join("tr");
    let a = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"x"}],"stop_reason":"end_turn"}}"#;
    let bg = r#"{"type":"user","toolUseResult":{"stdout":"","backgroundTaskId":"bq1"}}"#;
    let ag = r#"{"type":"user","toolUseResult":{"isAsync":true,"status":"async_launched","agentId":"ag2"}}"#;
    let lines = |v: &[&str]| v.iter().map(|x| format!("{x}\n")).collect::<String>();
    c.w(&tr.join("p.jsonl"), lines(&[bg, ag, r#"{"type":"user","message":{"content":"<task-id>bq1</task-id>\\n<status>completed</status>"}}"#, a]));
    c.w(&tr.join("h.jsonl"), lines(&[bg, r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t","name":"SubagentHandback","input":{}}]}}"#, r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#]));
    c.w(&tr.join("n.jsonl"), lines(&[bg, ag, r#"{"type":"user","message":{"content":"<task-id>bq1</task-id><status>failed</status> <task-id>ag2</task-id><status>completed</status>"}}"#, a]));
    c.w(&tr.join("s.jsonl"), lines(&[bg, r#"{"type":"user","message":{"content":"Successfully stopped task: bq1 <task-id>zz</task-id>"}}"#, a]));
    let mut t4 = format!("{}\tnew\tdev\tt7\t子 agent 的卡\therdr\n", B0 + 50);
    for x in ["p1", "h1", "n1", "s1"] {
        t4 += &format!("{}\tact\tdev\tt7\t等 {x}\t|\n", B0 + 51);
    }
    for (k, x) in ["p1", "h1", "n1", "s1"].iter().enumerate() {
        t4 += &format!("{}\twait\tdev\tt7\ton:subagent-{x}\t{}|\n", B0 + 52, k + 1);
    }
    w("notes/tasks/4.tsv", &t4);
    w("notes/999999", &format!("\nclaude\tt7\tdev\n/w d\n{}\n做了一件；下一步\n第二行\n", B0 + 9));
    w("tabs/t7/tab.tsv", "agent\tboss\ntask\t0012\n");
    c.w(&tr.join("c.jsonl"), lines(&[
        r#"{"type":"assistant","message":{"model":"m","usage":{"input_tokens":5}}}"#,
        r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"postTokens":12345}}"#,
        r#"{"type":"assistant","apiError":"usage_limit_reached","message":{"model":"<synthetic>"},"apiErrorParams":{"rate_limit_info":{"resetsAt":1794016800,"rateLimitType":"five_hour"}}}"#,
    ]));
    // kit context's other ways: a Codex's rollout (its folder), a Claude's own transcript (sessions/<pid>.json), a detail kept a minute
    w("home/.codex/sessions/2026/12/10/rollout-2026-12-10-x.jsonl", &lines(&[
        r#"{"type":"session_meta","payload":{"cwd":"/cx"},"cwd":"/cx"}"#,
        r#"{"type":"turn_context","payload":{"model":"gpt-6"}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":120000},"model_context_window":258400}}}"#,
    ]));
    w("home/.claude/sessions/1.json", "{\"sessionId\":\"s1\",\"cwd\":\"/p q\"}\n");
    w("home/.claude/projects/-p-q/s1.jsonl", "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-sonnet-4-5\",\"usage\":{\"input_tokens\":10,\"cache_read_input_tokens\":50000}}}\n");
    let _ = std::fs::create_dir_all(s0.join("home/.config/herdr-app/mods/agent-page")); // (kit note's status.json: pages/<tab>)
    w("ctx/required-deny.txt", "Bash(git push:*)\nWrite\n"); // (kit sync keeps it for kit codex-guard)
    let sl = r#"{"session_id":"abc-1","transcript_path":"/t/x.jsonl","cwd":"/w","model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"workspace":{"project_dir":"/p d"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"output_tokens":9,"cache_creation_input_tokens":1146,"cache_read_input_tokens":338452},"used_percentage":84.9},"rate_limits":{"five_hour":{"used_percentage":40.6,"resets_at":1794700000},"seven_day":{"used_percentage":100}}}"#;
    let s0s = s(&s0);
    let trs = s(&tr);
    let acw = r#"{"autoCompactWindow": 1000000}"#;
    // what is on stdin | settings.json (- none) | the command and its words
    let steps: Vec<(String, &str, &str)> = vec![
        (sl.into(), "-", "statusline"),
        (sl.into(), acw, "statusline"),
        (sl.into(), r#"{"modelSettings": {"claude-opus-5-5": {"autoCompactWindow": "200000"}}, "autoCompactWindow": 1000000}"#, "statusline"),
        (sl.into(), r#"{"modelSettings": {"claude-opus-5-5": {"autoCompactWindow": "auto"}}}"#, "statusline"),
        (sl.into(), r#"{"modelSettings": {"claude-opus-5-5": {"autoCompactWindow": {"x": 1}}}, "autoCompactWindow": 300000}"#, "statusline"),
        (r#"{"model":{"id":"m"},"context_window":{"current_usage":null,"context_window_size":200000}}"#.into(), "-", "statusline"),
        (r#"{"model":{"id":"m"},"context_window":{"current_usage":{"input_tokens":5000},"context_window_size":200000}}"#.into(), "-", "statusline"),
        (r##"{"session_id":"q\\"x","model" : { "id" : "m\\\\1", "display_name":"名字"},"context_window":{"used_percentage":3}}"##.into(), "-", "statusline"),
        ("{}".into(), "-", "statusline"),
        ("not json at all".into(), "-", "statusline"),
        ("".into(), "-", "statusline"),
        (r#"{"rate_limits": {"five_hour": {"resets_at": 5}}, "used_percentage": 7}"#.into(), "-", "statusline"),
        (sl.into(), "-", "handoff-hook"),
        (sl.into(), acw, "handoff-hook"),
        (r#"{"session_id":"s-9","prompt":"hi"}"#.into(), "-", "handoff-hook"),
        (r##"{"session_id":"s-9","prompt":"[#x] 不是新事"}"##.into(), "-", "handoff-hook"),
        (format!("{{\"session_id\":\"cx-1\",\"transcript_path\":\"{s0s}/x/.codex/sessions/rollout-1.jsonl\",\"prompt\":\"hi\"}}"), "-", "handoff-hook"),
        (format!("{{\"session_id\":\"cx-2\",\"transcript_path\":\"{s0s}/no/sessions/a/rollout-2.jsonl\",\"prompt\":\"hi\"}}"), "-", "handoff-hook"),
        (format!("{{\"session_id\":\"om-1\",\"transcript_path\":\"{s0s}/home/.omp/agent/sessions/o.jsonl\",\"prompt\":\"hi\"}}"), "-", "handoff-hook"),
        (r##"{"session_id":"h-1","prompt":"<hc from=\"t9\">[#herdr #1] 我做好了\n第二行</hc> <hc from=\"bad name\">[#x #1] 不算</hc><hc from=\"t3\">沒標卡</hc>"}"##.into(), "-", "handoff-hook"),
        (r##"{"session_id":"h-2","prompt":"x <hc from=\"home/t2\">[#ops #1] 另一則\t</hc>"}"##.into(), "-", "handoff-hook"),
        ("".into(), "-", "status --json"),
        (sl.into(), "-", "context --pid PID --tool claude --dir /x"),
        (sl.into(), r#"{"autoCompactWindow": 300000}"#, "context --pid PID"),
        (format!("{{\"session_id\":\"c\",\"transcript_path\":\"{trs}/c.jsonl\",\"model\":{{\"id\":\"m\"}},\"context_window\":{{\"context_window_size\":200000,\"current_usage\":{{\"input_tokens\":9000}}}}}}"), "-", "context --pid PID --tool claude-code"),
        (sl.into(), "-", "context --pid PID --tool codex"),
        (sl.into(), "-", "context --pid PID --tool claude --detail"),
        ("".into(), "-", "context --pid 1x"),
        ("".into(), "-", "context --pid PID --tool codex --dir /cx"),
        ("".into(), "-", "context --pid 1 --tool claude --dir /x"),
        ("".into(), "-", "setdetail"),
        ("".into(), "-", "context --pid 1 --tool claude --detail"),
        ("".into(), "-", "note --pid 999999 --json"),
        ("".into(), "-", "note --json --pid 999998"),
        ("".into(), "-", "note --pid 999999"),
        ("".into(), "-", "note 做了第一件；下一步 跑測試"),
        ("".into(), "-", "note 第二件 --task 1"),
        ("".into(), "-", "note --json 第三件 --tab t7"),
        ("".into(), "-", "note --page"),
        ("".into(), "-", "note --page --json"),
        ("".into(), "-", "note --json"),
        ("".into(), "-", "note"),
        ("".into(), "-", "note --history"),
        ("".into(), "-", "note --history --json"),
        ("".into(), "-", "note --history --agent boss --json"),
        ("".into(), "-", "note --history --dir /nowhere"),
        ("".into(), "-", "note --clear"),
        ("".into(), "-", "note"),
        ("".into(), "-", "note --task x hi"),
        ("".into(), "-", "hold rule x"),
        ("".into(), "-", "hold rule x --off"),
        ("".into(), "-", "hold rule x"),
        ("".into(), "-", "hold rule nope"),
        ("".into(), "-", "hold bad x"),
        ("".into(), "-", "status --json --lite --fields tasks,channels,office"),
        ("".into(), "-", "status --json --fields self,approvals,pending,sources,answered,relaunch,compact"),
        ("".into(), "-", "status --json --fields tasks, office"),
        ("".into(), "-", "status --json --since-hash 0"),
        ("".into(), "-", "status --json --with mine,mine"),
        ("".into(), "-", "sethold 00:00-23:59 1-7"),
        ("".into(), "-", "status --json --fields relaunch"),
        ("".into(), "-", "sethold 09:00-09:01"),
        ("".into(), "-", "status --json --fields relaunch"),
        ("".into(), "-", "sethold bad"),
        ("".into(), "-", "status --json --fields relaunch"),
        ("".into(), "-", "status"),
        ("".into(), "-", "status --json --fields nope"),
        ("".into(), "-", "setappr"),
        ("".into(), "-", "status --json --fields tasks"),
        (r#"{"tool_name":"Bash","tool_input":{"command":"ls && git push origin main"}}"#.into(), "-", "codex-guard"),
        (r#"{"tool_name":"Bash","tool_input":{"command":"ls -la\ncd x"}}"#.into(), "-", "codex-guard"),
        (r#"{"tool_name":"Bash","tool_input":{"command":"hc send t9 \"做好了\""}}"#.into(), "-", "codex-guard"),
        (r#"{"tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Add File: a.txt\n+x\n*** End Patch"}}"#.into(), "-", "codex-guard"),
        (r#"{"tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Update File: a.txt\n*** End Patch"}}"#.into(), "-", "codex-guard"),
        (r#"{"tool_name":"Read","tool_input":{"path":"x"}}"#.into(), "-", "codex-guard"),
        ("".into(), "-", "rmdeny"),
        (r#"{"tool_name":"Bash","tool_input":{"command":"git push"}}"#.into(), "-", "codex-guard"),
        (r#"{"agent_id":"A1B2","agent_type":"Explore"}"#.into(), "-", "subagent-hook"),
        (format!("{{\"agent_id\":\"p1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{trs}/p.jsonl\"}}"), "-", "subagent-hook"),
        (format!("{{\"agent_id\":\"h1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{trs}/h.jsonl\"}}"), "-", "subagent-hook"),
        (format!("{{\"agent_id\":\"n1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{trs}/n.jsonl\"}}"), "-", "subagent-hook"),
        (format!("{{\"agent_id\":\"s1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{trs}/s.jsonl\"}}"), "-", "subagent-hook"),
        (r#"{"agent_id":"zz9","agent_type":"x"}"#.into(), "-", "subagent-hook"),
        (r#"{"agent_type":"x"}"#.into(), "-", "subagent-hook"),
    ];
    let sr = t.join("sr");
    rm_rf(&sr);
    cp_r(&s0, &sr);
    let mut hgold = String::new();
    let (mut outs, mut kept): (Vec<(String, Vec<u8>)>, HashMap<u64, String>) = (vec![], HashMap::new());
    for (i, (input, st, a)) in steps.iter().enumerate() {
        let i = i as u64 + 1;
        let app = |p: &str, x: String| c.w(&sr.join(p), c.read(&sr.join(p)) + &x);
        if *a == "setdetail" {
            c.w(&sr.join("ctx/detail-1.json"), format!("{{\"tool\": \"claude\", \"at\": {}, \"cats\": []}}\n", B0 + 100 * (i + 1) - 10));
            continue;
        }
        if *a == "rmdeny" {
            let _ = std::fs::remove_file(sr.join("ctx/required-deny.txt"));
            continue;
        }
        if *a == "setappr" {
            app("machine.yaml", format!("approvals: {ts}/nope\nsigners: {ts}/nope\n"));
            continue;
        }
        if let Some(x) = a.strip_prefix("sethold ") {
            app("office.conf", format!("hold={x}\n"));
            continue;
        }
        let args: Vec<&str> = a.split_whitespace().collect();
        let (o, e, rc) = h.runh(i, input, st, &args);
        hgold += &format!("{i}\tout {} err {} exit {rc} state {}\n", gh(&o, &ts, &kh), gh(&e, &ts, &kh), sd(&sr, &ts, &kh));
        outs.push((format!("out.{i}"), o));
        if sr.join("ctx/claude-P").is_file() {
            kept.insert(i, c.read(&sr.join("ctx/claude-P")));
        }
    }
    let rg = c.read(&c.repo().join("tests/sh/rs-hooks-gold.txt"));
    let nc = hgold.lines().count();
    let (gl, hl): (Vec<&str>, Vec<&str>) = (rg.lines().collect(), hgold.lines().collect());
    let mut gd = vec![];
    for k in 0..gl.len().max(hl.len()) {
        if gl.get(k) != hl.get(k) {
            gl.get(k).iter().for_each(|x| gd.push(format!("< {x}")));
            hl.get(k).iter().for_each(|x| gd.push(format!("> {x}")));
        }
    }
    let nd = gd.iter().filter(|x| x.starts_with('>')).count();
    gd.iter().take(20).for_each(|x| c.say(&format!("  {x}")));
    let rx = c.read(&t.join("rs-exit"));
    let cnt = |p: &str| rx.lines().filter(|l| l.starts_with(p)).count();
    let nrs = rx.lines().filter(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        w.first() == Some(&"0") && w.get(1).is_some_and(|x| ["statusline", "handoff-hook", "subagent-hook", "status"].contains(x))
    }).count();
    let nb = rx.lines().filter(|l| l.split_whitespace().next() == Some("3")).count();
    c.say(&format!("kit-rs hooks: {} steps, {nc} against the bytes bash left, {nd} differ; kit-rs did {nrs}, left {nb} to bash (exit 3)", steps.len()));
    c.check(
        &format!("statusline, handoff-hook, subagent-hook: kit-rs the bytes bash left: out, err, exit code, the state folder (rs-hooks-gold.txt; {nc} steps, {nd} differ)"),
        !rg.is_empty() && gd.is_empty() && nc >= 70,
        &[&gd.join("\n")],
    );
    c.check(
        "kit-rs did them all itself (an omp session's handoff-hook, codex-guard with no required-deny.txt too) but status's usage (no --json, a block it does not have, a word too many) context and note but the panel's (approvals: kit-rs's since rs-lin9)",
        nrs >= 44 && nb == 5 && cnt("3 handoff-hook") == 0 && cnt("0 codex-guard") == 7 && cnt("3 codex-guard") == 0 && cnt("3 status") == 3 && cnt("3 context") == 2 && cnt("0 context") == 7 && cnt("0 note") >= 15 && cnt("0 subagent-hook") == 7,
        &[&rx],
    );
    // $(cat "$T"/out.*): each step's out, in the names' order
    outs.sort_by(|x, y| x.0.cmp(&y.0));
    let o = cs(&outs.iter().flat_map(|x| x.1.clone()).collect::<Vec<u8>>());
    let line = |x: &str| o.lines().any(|l| l == x);
    c.check(
        "context: the status line's numbers, the window settings.json sets, compacted since and stopped at the limit; note --pid --json: a note, its tab's card; none",
        line(r#"{"tool": "claude", "used": 339600, "window": 400000, "pct": 85, "source": "statusline", "model": "claude-opus-5-5"}"#)
            && line(r#"{"tool": "claude", "used": 339600, "window": 300000, "pct": 100, "source": "statusline", "model": "claude-opus-5-5"}"#)
            && line(r#"{"tool": "claude", "used": 12345, "window": 200000, "pct": 6, "source": "compacted", "model": "m", "limit": {"until": 1794016800000, "kind": "five_hour"}}"#)
            && o.contains(r#"{"pid": 999999, "session": null, "tool": "claude", "dir": "/w d", "at": 1796700009, "text": "做了一件；下一步\n第二行", "tab": "t7", "agent": "dev", "task": 12}"#)
            && o.contains(r#"{"pid": 999998, "session": null, "tool": null"#),
        &[&o],
    );
    c.check(
        "context: a Codex's rollout (Codex's way of counting), a Claude's own transcript, a detail kept a minute",
        line(r#"{"tool": "codex", "used": 120000, "window": 258400, "pct": 44, "source": "rollout", "model": "gpt-6"}"#)
            && line(r#"{"tool": "claude", "used": 50010, "window": 200000, "pct": 25, "source": "transcript", "model": "claude-sonnet-4-5"}"#)
            && o.contains("\"cats\": []"),
        &[&o],
    );
    let st = c.read(&sr.join("state.tsv"));
    c.check(
        "hold: held kept in state.tsv, --off takes it out; an item no source has, a kind it has not: said",
        st.lines().any(|l| l.starts_with("held\trule:x\t1796")) && st.lines().any(|l| l == "other\ta\tb") && cnt("0 hold") == 3 && cnt("1 hold") == 2,
        &[&st, &rx],
    );
    let t1 = c.read(&sr.join("notes/tasks/1.tsv"));
    let sj = c.read(&sr.join("home/.config/herdr-app/mods/agent-page/pages/t7/status.json"));
    c.check(
        "note: written (its file, history, the card's note line, the tab's status.json by kit), read back, the history, cleared",
        t1.lines().any(|l| l.ends_with("\tnote\tboss\tt7\t第二件\t"))
            && c.read(&sr.join("notes/history.tsv")).contains("第三件")
            && sj.contains("\"by\": \"kit\"")
            && o.contains("進度記下了")
            && o.contains("\"file\": \"S/home/.config/herdr-app/mods/agent-page/pages/t7/status.json\"")
            && o.contains("還沒寫過進度")
            && o.contains("\"notes\": [{\"pid\": P"),
        &[&t1, &sj, &o],
    );
    c.check(
        "status --json: the channels (conf and cards), sources, relaunch (a gone pid out), compact, answered, hold",
        o.contains(r#"{"name": "herdr", "repos": ["kit", "herdr"], "agents": ["dev", "qa"], "configured": true"#)
            && o.contains("\"name\": \"new-ch\"")
            && o.contains("\"source\": \"https://example.com/x/lib.git\"")
            && o.contains(r#"{"address": "home/t3", "tool": "claude", "what": "rule"}"#)
            && !o.contains("\"address\": \"t9\"")
            && o.contains("\"hold\": \"00:00-23:59 1-7\"")
            && o.contains("\"hash\": \"")
            && o.contains("\"mine\": {"),
        &[&o],
    );
    let out = |i: u64| outs.iter().find(|x| x.0 == format!("out.{i}")).map(|x| String::from_utf8_lossy(&x.1).into_owned()).unwrap_or_default();
    let k1 = kept.get(&1).cloned().unwrap_or_default();
    c.check(
        "statusline: the line, the numbers kept",
        out(1).contains("Opus 5.5 · context 85%（339k / 400k）") && k1.contains("\"used\": 339600, \"window\": 400000, \"pct\": 85"),
        &[&out(1), &k1],
    );
    c.check(
        "handoff-hook: told once at 80 %, a nudge for the user's words, Codex's rollout",
        out(13).contains("context is 85% full") && out(14).is_empty() && out(15).contains("open a card for it first") && out(16).is_empty() && out(17).contains("context is 84% full (220k of 258k tokens)"),
        &[&out(13), &out(14), &out(15), &out(16), &out(17)],
    );
    c.check(
        "handoff-hook: the hc messages naming a card kept on it (not a bad name, not one with no card)",
        t1.lines().any(|l| seq(l, "\thc\t", "我做好了 第二行", false)) && t1.lines().any(|l| seq(l, "\thc\t", "另一則", false)) && !t1.contains("不算") && !t1.contains("沒標卡"),
        &[&t1],
    );
    c.check(
        "codex-guard: tools.deny a piece at a time (git push after &&), Write: no new file; hc send with no card: sendcheck's deny; the rest: nothing",
        o.contains("kit: Bash(git push:*) is not allowed (tools.deny)") && o.contains("kit: Write is not allowed (tools.deny)") && o.contains("hc send") && o.lines().filter(|l| l.contains("permissionDecision")).count() >= 3,
        &[&o],
    );

    // codex-guard: what Codex sent and kit cannot read (on purpose not as bash: it let it through): JSON broken or empty, no
    // tool_name, tool_input.command missing, not a string or empty: said no to, why written; another tool: let through; a machine
    // surely without tools.only and tools.deny: let through all the same (rules that cannot be read: no, as always)
    let rsw = s(&f.join("kit-rs"));
    let cgr = |d: &Path, input: &str| {
        let env = vec![format!("AGENTKIT_CONFIG={}", s(d)), format!("HOME={}/home", s(d)), format!("KIT_RS={rsw}"), "HC_TERMINAL_ID=t7".into()];
        cs(&h.run2(&env, &[rsw.clone(), "codex-guard".into()], input.as_bytes()).0)
    };
    let (cg0, cg1) = (t.join("cg0"), t.join("cg1"));
    let _ = std::fs::create_dir_all(cg0.join("home"));
    let _ = std::fs::create_dir_all(cg1.join("home"));
    c.w(&cg1.join("ctx/required-deny.txt"), "Bash(git push:*)\n");
    let (mut cgn, mut cgbad) = (0, String::new());
    for (why, x) in [
        ("不是 JSON 物件", "not json"),
        ("不是 JSON 物件", "[]"),
        ("空的", ""),
        ("沒有 tool_name", "{}"),
        ("沒有 tool_name", r#"{"tool_input":{"command":"git push"}}"#),
        ("沒有 tool_name", r#"{"tool_name":5,"tool_input":{"command":"git push"}}"#),
        ("沒有 tool_input.command", r#"{"tool_name":"Bash","tool_input":{}}"#),
        ("tool_input.command 不是字串", r#"{"tool_name":"Bash","tool_input":{"command":5}}"#),
        ("tool_input.command 不是字串", r#"{"tool_name":"Bash","tool_input":{"command":null}}"#),
        ("tool_input.command 是空的", r#"{"tool_name":"apply_patch","tool_input":{"command":""}}"#),
    ] {
        let got = cgr(&cg1, x);
        if got == format!("{{\"hookSpecificOutput\": {{\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: codex-guard 讀不懂 Codex 送來的內容（{why}），不讓它執行\"}}}}") {
            cgn += 1;
        } else {
            cgbad += &format!(" [{why}: {got}]");
        }
    }
    let cg2 = cgr(&cg1, r#"{"tool_name":"Read","tool_input":{"path":"x"}}"#);
    let cg3 = cgr(&cg0, "not json");
    let cg4 = cgr(&cg1, r#"{"tool_name":"Bash","tool_input":{"command":"git status"}}"#);
    c.check(
        "codex-guard: not a JSON object ([] too), empty, {}, no tool_name or not a string, command missing, not a string (null too), empty: denied as 讀不懂 (each, the reason as it is); Read: let through; no rules here: not JSON let through; git status: not denied",
        cgn == 10 && cgbad.is_empty() && cg2.is_empty() && cg3.is_empty() && !cg4.contains("\"deny\""),
        &[&cgbad, &cg2, &cg3, &cg4],
    );
    c.check("subagent-hook: the action waiting on that sub-agent met", t1.lines().any(|l| l.contains("\tmet\t")), &[&t1]);
    let t4 = c.read(&sr.join("notes/tasks/4.tsv"));
    let any = |a: &str, b: &str, end: bool| t4.lines().any(|l| seq(l, a, b, end));
    c.check(
        "subagent-hook: a sub-agent waiting for its own background work (no handback, a command not done): progress, its wait not met; handed back, or nothing still running: met (#152 action 70)",
        any("\tprog\t", "\t1|paused", true)
            && !any("\tmet\t", "\t1|", false)
            && any("\tmet\t", "\t2|done", true)
            && any("\tmet\t", "\t3|done", true)
            && any("\tmet\t", "\t4|done", true)
            && c.read(&sr.join("notes/tasks/events.tsv")).contains("\ton\tsubagent-p1\tpaused\t"),
        &[&t4],
    );
    // (#152 action 76) handing back with a shell of its own (Bash run_in_background) still running, not named in the hand back:
    // blocked, told its id and command; one done, stopped, or named: let go; paused (no hand back): not blocked
    let u = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_9","name":"Bash","input":{"command":"until grep -q done /x/log; do sleep 30; done","run_in_background":true}}]}}"#;
    let v = r#"{"type":"user","message":{"content":[{"tool_use_id":"toolu_9","type":"tool_result","content":"running"}]},"toolUseResult":{"stdout":"","backgroundTaskId":"bw7"}}"#;
    let hb = |m: &str| format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"id\":\"toolu_z\",\"name\":\"SubagentHandback\",\"input\":{{\"message\":\"{m}\"}}}}]}}}}");
    c.w(&tr.join("b1.jsonl"), lines(&[u, v, &hb("做完了")]));
    c.w(&tr.join("b2.jsonl"), lines(&[u, v, r#"{"type":"user","message":{"content":"Successfully stopped task: bw7"}}"#, &hb("做完了")]));
    c.w(&tr.join("b3.jsonl"), lines(&[u, v, &hb("做完了；bw7 留著等 CI")]));
    c.w(&tr.join("b4.jsonl"), lines(&[u, v, a]));
    let mut sb = HashMap::new();
    for x in ["b1", "b2", "b3", "b4"] {
        let env = vec![format!("AGENTKIT_CONFIG={}", s(&sr)), format!("HOME={}/home", s(&sr)), "KIT_RS_SH=/nonexistent".into()];
        let input = format!("{{\"agent_id\":\"{x}\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{trs}/{x}.jsonl\"}}");
        sb.insert(x, String::from_utf8_lossy(&h.run2(&env, &[s(&c.kit_rs()), "subagent-hook".into()], input.as_bytes()).0).into_owned());
    }
    let r1 = json(&sb["b1"], "reason");
    c.check(
        "subagent-hook (#152 action 76): handed back with its background shell still running: blocked, its id and command said; stopped, or named in the hand back: let go; paused: not blocked",
        json(&sb["b1"], "decision") == "block" && r1.contains("bw7（until grep -q done /x/log; do sleep 30;") && r1.contains("TaskStop") && sb["b2"].is_empty() && sb["b3"].is_empty() && sb["b4"].is_empty(),
        &[&sb["b1"], &sb["b2"], &sb["b3"], &sb["b4"]],
    );

    // ---------- handoff-hook on an omp session with numbers (#291: omp_ctx is kit-rs's now): its last reply's usage, what came
    // after it (text, an image), a contextSnapshot less a history rewrite with a model change, a compaction since; no models.db:
    // kit's guess of the window. Bash's bytes from tests/gold/rs-hooks
    let om = t.join("omp");
    let oms = s(&om);
    c.w(&om.join("agent/sessions/a.jsonl"), lines(&[
        r#"{"type":"session"}"#,
        r#"{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-opus-5-5","usage":{"input":800000,"cacheRead":20000,"cacheWrite":7},"stopReason":"stop"}}"#,
        r#"{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"ab \"c\" \\\\ d"},{"type":"image","data":"x"},{"type":"text","text":"e"}]},"details":{"text":"not sent"}}"#,
    ]));
    c.w(&om.join("agent/sessions/b.jsonl"), lines(&[
        r#"{"type":"model_change","model":"anthropic/claude-sonnet-4-5"}"#,
        r#"{"type":"message","message":{"role":"assistant","contextSnapshot":{"promptTokens":171000},"historyRewriteTokensRemoved":5000,"stopReason":"stop"}}"#,
        r#"{"type":"message","message":{"role":"assistant","usage":{"input":1},"stopReason":"aborted"}}"#,
    ]));
    c.w(&om.join("agent/sessions/c.jsonl"), lines(&[
        r#"{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-x","usage":{"input":10},"stopReason":"stop"}}"#,
        r#"{"type":"compaction","tokensAfter":185000}"#,
    ]));
    // codex-guard with no required-deny.txt: the team's rules there but not read are denied, not let through: a source line
    // machine.yaml has empty (- and - ""), machine.yaml with a yaml error, a source's kit.yaml or required-deny.txt there but not
    // readable (a folder in its place: read fails, as when locked or no permission), a kit.yaml with a yaml error
    let (cgd, cgs) = (t.join("cg"), t.join("cgs"));
    let cgr = || {
        let (o, rc) = h.run2(&[format!("AGENTKIT_CONFIG={}", s(&cgd))], &[rsw.clone(), "codex-guard".into()], br#"{"tool_name":"Bash","tool_input":{"command":"git push origin main"}}"#);
        cs(&[o, format!(".{rc}\n").into_bytes()].concat())
    };
    let cgm = |y: &str| {
        rm_rf(&cgd);
        rm_rf(&cgs);
        let _ = std::fs::create_dir_all(cgd.join("ctx"));
        c.w(&cgs.join("kit.yaml"), "required:\n  tools:\n    deny:\n      - Bash(rm:*)\n");
        c.w(&cgd.join("machine.yaml"), format!("sources:\n  - {}\n{y}added: []\n", s(&cgs)));
    };
    let mut cg = String::new();
    for y in ["  -\n", "  - \"\"\n", "not yaml here\n"] {
        cgm(y);
        cg += &(cgr() + "|");
    }
    cgm("");
    let _ = std::fs::remove_file(cgs.join("kit.yaml"));
    let _ = std::fs::create_dir(cgs.join("kit.yaml"));
    cg += &(cgr() + "|");
    cgm("");
    c.w(&cgs.join("kit.yaml"), "required:\n  oops\n bad: [\n");
    cg += &(cgr() + "|");
    cgm("");
    let _ = std::fs::create_dir(cgd.join("ctx/required-deny.txt"));
    cg += &(cgr() + "|");
    cgm("");
    let c0 = cgr();
    let one = "{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: the team's tool rules (required.tools.deny: ctx/required-deny.txt, machine.yaml or a source's kit.yaml) cannot be read, so nothing runs until it is fixed: run kit check\"}}\n.0|";
    c.check(
        "codex-guard, no required-deny.txt: an empty source line (- and - \"\"), machine.yaml or a kit.yaml with a yaml error, a kit.yaml or required-deny.txt there but not readable: denied, not let through; all read: let through",
        cg == one.repeat(6) && c0 == ".0",
        &[&cg, &c0],
    );
    // oh r SESSION : kit handoff-hook on that omp session, a state folder of its own
    let oh = |x: &str| {
        let d = t.join(format!("oh-r-{x}"));
        rm_rf(&d);
        let _ = std::fs::create_dir_all(&d);
        let env = vec![format!("AGENTKIT_CONFIG={}", s(&d)), format!("PI_CODING_AGENT_DIR={oms}/agent"), format!("KIT_RS={rsw}")];
        let input = format!("{{\"session_id\":\"om-{x}\",\"transcript_path\":\"{oms}/agent/sessions/{x}.jsonl\",\"prompt\":\"hi\"}}");
        let (o, rc) = h.run2(&env, &[h.kit.clone(), "handoff-hook".into()], input.as_bytes());
        cs(&[o, format!(".{rc}\n").into_bytes()].concat())
    };
    let mut od = String::new();
    for x in ["a", "b", "c"] {
        let y = cs(&g.next("omp"));
        let z = oh(x);
        if y != z || z.strip_suffix(".0").unwrap_or(&z).is_empty() {
            od += &format!(" {x}");
            c.say(&format!("  {x}:\n{}", first_diff(y.as_bytes(), z.as_bytes())));
        }
    }
    let rx = c.read(&t.join("rs-exit"));
    c.check(
        "handoff-hook, omp sessions (usage and what came after, a snapshot less a rewrite, compacted): kit-rs the bytes bash printed, none left to bash",
        od.is_empty() && !rx.lines().any(|l| l.starts_with("3 handoff-hook")),
        &[&od],
    );
}
