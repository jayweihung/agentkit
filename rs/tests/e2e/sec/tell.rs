//! kit add / rm / sync tell the open agents what changed for them (kit 0.14.0, kit api 1.19) (tests/sh/tell.sh,
//! tests/ps/tell.ps1). A fake hc (Herdr's): ls and get from files, every call in a log; send --queue answers queued (or, as an
//! older hc, refuses the flag: then --if idle, typed only to an idle one). The sh side's steps (its "sh:" run; the "ps:" run
//! was kit.ps1's) on Linux and macOS, the ps side's own on Windows.
use crate::ctx::{json, Ctx, Out};
use std::collections::BTreeMap;
use std::path::Path;

/// a JSON string's text (its quotes off, \ escapes read); anything else as it is
fn uq(v: &str) -> String {
    let Some(s) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else { return v.to_string() };
    let (mut o, mut c) = (String::new(), s.chars());
    while let Some(x) = c.next() {
        if x != '\\' {
            o.push(x);
            continue;
        }
        match c.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('r') => o.push('\r'),
            Some('b') => o.push('\u{8}'),
            Some('f') => o.push('\u{c}'),
            Some('u') => {
                let h: String = c.by_ref().take(4).collect();
                let mut n = u32::from_str_radix(&h, 16).unwrap_or(0xFFFD);
                if (0xD800..0xDC00).contains(&n) && c.as_str().starts_with("\\u") {
                    let l: String = c.by_ref().skip(2).take(4).collect();
                    n = 0x10000 + ((n - 0xD800) << 10) + (u32::from_str_radix(&l, 16).unwrap_or(0xDC00) - 0xDC00);
                }
                o.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
            }
            Some(y) => o.push(y),
            None => {}
        }
    }
    o
}
/// the array at KEY of JSON J: each element's leaves (keys below it joined by "."; strings without their quotes), in order;
/// None: not JSON or no KEY there
fn objs(j: &str, key: &str) -> Option<Vec<BTreeMap<String, String>>> {
    let d = kit_rs::json::Doc::parse(j.as_bytes()).ok()?;
    let mut r: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    let mut there = false;
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let mut p: Vec<&str> = l.split('\t').collect();
        let Some(v) = p.pop() else { continue };
        if p.first() != Some(&key) {
            continue;
        }
        there = true;
        if let Some(i) = p.get(1).and_then(|x| x.parse::<usize>().ok()) {
            r.entry(i).or_default().insert(p[2..].join("."), uq(v));
        }
    }
    there.then(|| r.into_values().collect())
}
/// objs(J, "agents") by address
fn agents(j: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    objs(j, "agents").unwrap_or_default().into_iter().map(|m| (m.get("address").cloned().unwrap_or_default(), m)).collect()
}
fn m(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// Python's truth of a JSON value
fn truthy(v: Option<&String>) -> bool {
    v.is_some_and(|v| !matches!(v.as_str(), "false" | "null" | "0" | "" | "[]" | "{}"))
}
/// grep -qx
fn line(s: &str, l: &str) -> bool {
    s.split('\n').any(|x| x == l)
}
/// kit ARGS's stdout (unix): its stderr into ERR
fn kit_err(t: &Ctx, err: &Path, args: &[&str]) -> Out {
    let k = t.kit_rs().to_string_lossy().into_owned();
    let e = err.to_string_lossy().into_owned();
    let mut a = vec!["-c", "e=$1; shift; exec \"$0\" \"$@\" 2>\"$e\"", k.as_str(), e.as_str()];
    a.extend_from_slice(args);
    t.run("sh", &a)
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return win(t);
    }
    let fh = t.dir().join("fakehc");
    let hc = t.bin().join("hc");
    t.w(& &hc,
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$FH/log"
case "$1 $*" in "send "*" /reload-plugins") printf '%s\n' "from=${HC_TERMINAL_ID-}" >> "$FH/from";; esac
case $1 in
  ls) cat "$FH/ls.json";;
  get) cat "$FH/get-$2.json" 2>/dev/null || exit 1;;
  send) case " $* " in
          *" --help "*) [ -f "$FH/tiers" ] && echo "usage: hc send [--queue] [--key K] [--digest] [--now]";;
          *" --digest "*) echo '{"ok":true}';;
          *" --queue "*) [ -f "$FH/old" ] && { echo '{"error":{"hint":"see `hc --help`","kind":"usage","message":"unexpected argument '"'"'--queue'"'"' found"}}'; exit 2; }
                         echo '{"queued":true,"status":"working","turn":3}';;
          *" --if idle "*) [ "$(cat "$FH/status-$5" 2>/dev/null)" = idle ] || { echo '{"error":{"kind":"status_mismatch"}}'; exit 1; }; echo '{"status":"working"}';;
        esac;;
esac
exit 0
"#,
    );
    t.run("chmod", &["755", &hc.to_string_lossy()]);
    let _ = std::fs::create_dir_all(&fh);
    t.env("FH", &fh);
    // the terminals' process (one of mine: no other account under it)
    let mut sleeper = std::process::Command::new("sleep").arg("300").spawn().expect("sleep");
    let sp = sleeper.id();
    let tag = "sh";
    let s = t.dir().join(format!("src-{tag}"));
    t.set_home(&format!("home-{tag}"));
    let h = t.home();
    let d = h.join("proj");
    for x in [h.join(".codex"), h.join(".omp/agent"), d.clone()] {
        let _ = std::fs::create_dir_all(x);
    }
    t.w(&s.join("skills/ts/SKILL.md"), "---\nname: ts\ndescription: d\n---\nx\n");
    t.w(&s.join("rules/tr.md"), "Rule.\n");
    t.w(&s.join("mcp/tm.yaml"), "command: echo\nargs: [x]\n");
    t.w(&s.join("plugins/tp/.claude-plugin/plugin.json"), "{\"name\": \"tp\", \"description\": \"p\"}\n");
    t.w(&s.join("plugins/tp/hooks/h.json"), "{\"hooks\": {}}\n");
    let (hs, ds) = (h.display().to_string(), d.display().to_string());
    t.w(& &fh.join("ls.json"),
        format!("{{\"terminals\":[{{\"address\":\"t1\",\"agent\":\"claude-code\",\"cwd\":\"{hs}\",\"state\":\"live\",\"status\":\"idle\"}},{{\"address\":\"t2\",\"agent\":\"codex\",\"cwd\":\"{hs}\",\"state\":\"live\",\"status\":\"working\"}},{{\"address\":\"t3\",\"agent\":\"pi\",\"cwd\":\"{hs}\",\"state\":\"live\",\"status\":\"working\"}},{{\"address\":\"t4\",\"agent\":\"claude-code\",\"cwd\":\"{ds}\",\"state\":\"live\",\"status\":\"done\"}},{{\"address\":\"t5\",\"cwd\":\"{hs}\",\"state\":\"live\",\"status\":\"idle\"}},{{\"address\":\"m/t9\",\"agent\":\"claude-code\",\"cwd\":\"{hs}\",\"state\":\"live\",\"status\":\"idle\"}}]}}\n"),
    );
    for a in ["t1", "t2", "t3", "t4"] {
        let c = if a == "t4" { &ds } else { &hs };
        t.w(&fh.join(format!("get-{a}.json")), format!("{{\"address\":\"{a}\",\"pid\":{sp},\"foreground\":{{\"pid\":{sp},\"cwd\":\"{c}\"}},\"status\":{{\"app\":\"x\",\"state\":\"idle\"}},\"status_ms\":1}}\n"));
    }
    let (log, old) = (fh.join("log"), fh.join("old"));
    let _ = std::fs::remove_file(&old);
    let _ = std::fs::remove_file(&log);
    let sends = |t: &Ctx, p: &str| t.read(&log).split('\n').filter(|l| l.starts_with(p)).count();
    let kc = h.join(".config/agentkit");
    let relq = kc.join("notes/pending/relaunch");
    t.kit(&["init", &s.to_string_lossy()]);
    let lg = t.read(&log);
    t.check(
        &format!("{tag}: kit init: no agent told (kit init is not a change for them; the Herdr notice of a new question for jay is not telling an agent)"),
        !lg.split('\n').any(|l| !l.is_empty() && !l.starts_with("doc set notice.kit-ask ")),
        &[&lg],
    );
    let ae = t.dir().join(format!("{tag}-a.err"));
    t.env("HC_TERMINAL_ID", "t7"); // kit run from an agent's terminal (#377)
    let o = kit_err(t, &ae, &["add", "skill", "ts", "--json"]);
    t.unenv("HC_TERMINAL_ID");
    let a = agents(o.text());
    let mut ks: Vec<&String> = a.keys().collect();
    ks.sort();
    t.check(
        &format!("{tag}: kit add skill --json: omp gets /reload-plugins queued, Claude and Codex see it by themselves; t5 (no agent), m/t9 (another machine) not there"),
        o.rc == 0
            && ks == ["t1", "t2", "t3", "t4"]
            && a.get("t3") == Some(&m(&[("address", "t3"), ("tool", "omp"), ("need", "reload"), ("sent", "false"), ("queued", "true")]))
            && a.get("t1").and_then(|x| x.get("need")).map(String::as_str) == Some("none")
            && a.get("t2").and_then(|x| x.get("need")).map(String::as_str) == Some("none")
            && a.get("t1").and_then(|x| x.get("queued")).is_some_and(|v| !truthy(Some(v))),
        &[&o],
    );
    let ee = t.read(&ae);
    t.check(
        &format!("{tag}: kit add: hc send --queue --key reload, once, and said on stderr"),
        sends(t, "send") == 1 && line(&t.read(&log), "send --json --queue --key reload t3 /reload-plugins") && ee.contains("已排隊告訴 t3"),
        &[&t.read(&log), &ee],
    );
    let fr = t.read(&fh.join("from"));
    t.check(
        &format!("{tag}: kit add from an agent's terminal: /reload-plugins sent not as that terminal (hc types it as is, not in its <hc from=…> wrapper)"),
        fr == "from=\n",
        &[&fr],
    );
    t.w(&log, "");
    t.kit(&["add", "rule", "tr"]);
    let lg = t.read(&log);
    let p1 = "send --json --queue --key reload:kit 剛把規則 tr 加到整個帳號（這個對話開始時還沒有）：請先讀 ";
    t.check(
        &format!("{tag}: kit add rule: Claude and omp get a message where it is (no relaunch), Codex nothing (it reads AGENTS.md every turn)"),
        lg.split('\n').any(|l| l.strip_prefix(p1).is_some_and(|r| r.contains("tr.md，之後照它做 t1 kit 剛把規則 tr")))
            && lg.contains(" t3 kit 剛把規則 tr")
            && lg.contains(" t4 kit 剛把規則 tr")
            && !lg.split('\n').any(|l| l.strip_prefix("send ").is_some_and(|r| r.contains(" t2 ")))
            && !relq.exists(),
        &[&lg],
    );
    t.w(&log, "");
    let mj = t.kit_out(&["add", "mcp", "tm", "--json"]).text().to_string();
    let rl = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    let need: BTreeMap<String, String> = agents(&mj).into_iter().map(|(k, v)| (k, v.get("need").cloned().unwrap_or_default())).collect();
    let want_rl: Vec<BTreeMap<String, String>> = [("t1", "claude"), ("t2", "codex"), ("t4", "claude")].iter().map(|(a, tl)| m(&[("address", a), ("tool", tl), ("what", "MCP")])).collect();
    t.check(
        &format!("{tag}: kit add mcp: Claude (kit-mcp not used here) and Codex need a relaunch: not sent; relaunch=auto (no office.conf): not asked, kit status --json lists them; omp /reload-plugins"),
        need == m(&[("t1", "relaunch"), ("t2", "relaunch"), ("t3", "reload"), ("t4", "relaunch")]) && sends(t, "send") == 1 && !relq.exists() && objs(&rl, "relaunch") == Some(want_rl),
        &[&mj, &rl, &t.read(&log)],
    );
    let oc = kc.join("office.conf");
    let no_hold = |t: &Ctx| {
        let k: String = t.read(&oc).split_inclusive('\n').filter(|l| !l.starts_with("hold=")).collect();
        t.w(&oc, k);
    };
    t.w(&oc, t.read(&oc) + "hold=00:00-23:59 1-7\n"); // (#151: a trading machine in market hours)
    let hj = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    let ho = t.kit(&["self-update"]);
    no_hold(t);
    let hj2 = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    t.check(
        &format!("{tag}: office.conf hold= now: status lists no relaunch, says the hold; self-update refused (held); after it: listed again, hold null"),
        objs(&hj, "relaunch") == Some(vec![])
            && json(&hj, "hold") == "00:00-23:59 1-7"
            && ho.rc != 0
            && ho.has("hold=00:00-23:59 1-7")
            && objs(&hj2, "relaunch").is_some_and(|v| v.len() == 3)
            && json(&hj2, "hold") == "null",
        &[&hj, &ho, &hj2],
    );
    // spaces; past midnight; past Sunday; one it cannot read (held, the safe side)
    let mut hv = String::new();
    for x in ["  00:00-23:59 \t 1-7 ", "23:59-23:58 1-7", "00:00-23:59 7-6", "8:30-13:40"] {
        t.w(&oc, t.read(&oc) + &format!("hold={x}\n"));
        let j = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
        let hold = json(&j, "hold");
        hv += &format!("{} {}|", if hold == "null" { "None" } else { hold.as_str() }, objs(&j, "relaunch").map_or(0, |v| v.len()));
        no_hold(t);
    }
    t.check(
        &format!("{tag}: hold= with spaces at the ends and between, past midnight, past Sunday: held; one kit cannot read: held too (it says so)"),
        hv == "00:00-23:59 1-7 0|23:59-23:58 1-7 0|00:00-23:59 7-6 0|8:30-13:40 0|",
        &[&hv],
    );
    t.kit(&["pending", "add", "--no-task", "t", "舊的", "--id", "relaunch", "--keep"]);
    t.kit(&["sync"]);
    t.check(&format!("{tag}: kit sync, relaunch=auto: a relaunch question still there taken off"), !relq.exists(), &[&t.read(&relq)]);
    t.w(&oc, t.read(&oc) + "relaunch=ask\n");
    t.w(&log, "");
    t.kit(&["add", "plugin", "tp"]);
    // kit places a plugin through the tools' own CLIs (claude/codex/omp plugin install): a machine without them gets none
    let on_path = |t: &Ctx, n: &str| t.run("sh", &["-c", "command -v \"$0\" >/dev/null", n]).rc == 0;
    if on_path(t, "claude") && on_path(t, "codex") && on_path(t, "omp") {
        let lg = t.read(&log);
        t.check(
            &format!("{tag}: kit add plugin with hooks: Claude /reload-plugins, omp and Codex a relaunch"),
            line(&lg, "send --json --queue --key reload t1 /reload-plugins") && line(&lg, "send --json --queue --key reload t4 /reload-plugins") && sends(t, "send") == 2 && t.read(&relq).contains("t2 Codex、t3 omp"),
            &[&lg, &t.read(&relq)],
        );
    } else {
        t.skip(&format!("{tag}: kit add plugin (claude, codex and omp are not all installed here)"));
    }
    t.w(&log, "");
    t.w(&fh.join("status-t1"), "idle\n");
    t.w(&old, "");
    let re = t.dir().join(format!("{tag}-r.err"));
    let rj = kit_err(t, &re, &["rm", "skill", "ts", "--json"]);
    let a = agents(rj.text());
    let ee = t.read(&re);
    let f = |x: &str, k: &str| a.get(x).and_then(|m| m.get(k)).cloned();
    t.check(
        &format!("{tag}: an hc without --queue: typed with --if idle to the idle one (t1), the busy ones left and said"),
        line(&t.read(&log), "send --json --if idle t1 kit 剛從整個帳號拿掉技能 ts：之後不要再用它")
            && truthy(f("t1", "sent").as_ref())
            && f("t1", "queued").is_some_and(|v| !truthy(Some(&v)))
            && f("t3", "sent").is_some_and(|v| !truthy(Some(&v)))
            && f("t3", "need").as_deref() == Some("reload")
            && ee.contains("在忙的沒告訴")
            && ee.contains("t3：kit 剛從整個帳號拿掉技能 ts"),
        &[&rj, &ee, &t.read(&log)],
    );
    let _ = std::fs::remove_file(&old);
    t.w(&log, "");
    let dd = d.to_string_lossy().into_owned();
    t.kit(&["add", "--dir", &dd, "skill", "ts", "--no-tell"]);
    t.check(&format!("{tag}: --no-tell: hc not asked"), t.read(&log).is_empty(), &[&t.read(&log)]);
    t.kit(&["rm", "--dir", &dd, "skill", "ts"]);
    let lg = t.read(&log);
    t.check(
        &format!("{tag}: kit rm --dir: only the agent in that folder is told (這個資料夾)"),
        lg.split('\n').any(|l| l.strip_prefix("send ").is_some_and(|r| r.contains(" t4 kit 剛從這個資料夾拿掉技能 ts"))) && sends(t, "send --json") == 1,
        &[&lg],
    );
    // (#305) an hc with tiers: 「kit 剛從…拿掉…」 a notice (--digest), said as queued
    t.kit(&["add", "--dir", &dd, "skill", "ts", "--no-tell"]);
    t.w(&log, "");
    t.w(&fh.join("tiers"), "");
    let dg = t.kit(&["rm", "--dir", &dd, "skill", "ts"]);
    let _ = std::fs::remove_file(fh.join("tiers"));
    let lg = t.read(&log);
    t.check(
        &format!("{tag}: an hc with tiers (#305): kit rm's 「kit 剛從…拿掉…」 sent --digest, said as queued"),
        line(&lg, "send --json --digest t4 kit 剛從這個資料夾拿掉技能 ts：之後不要再用它") && !lg.split('\n').any(|l| l.strip_prefix("send --json --queue ").is_some_and(|r| r.contains("剛從"))) && dg.has("已排隊告訴 t4"),
        &[&lg, &dg],
    );
    t.w(&log, "");
    let sj = t.kit_out(&["sync", "--json"]);
    t.check(
        &format!("{tag}: kit sync with nothing changed: hc not asked, agents []"),
        sj.rc == 0 && t.read(&log).is_empty() && objs(sj.text(), "agents") == Some(vec![]),
        &[&sj, &t.read(&log)],
    );
    let _ = sleeper.kill();
    let _ = sleeper.wait();
}

/// tests/ps/tell.ps1: the same fake hc, PowerShell's
fn win(t: &mut Ctx) {
    let fh = t.dir().join("fakehc");
    let s = t.dir().join("src-tell");
    let h = t.home();
    let d = h.join("proj");
    t.w(& &fh.join("fake.ps1"),
        r#"$log = Join-Path $env:FH 'log'; [IO.File]::AppendAllText($log, ($args -join ' ') + "`n")
switch ($args[0]) {
    'ls' { [Console]::Out.WriteLine([IO.File]::ReadAllText((Join-Path $env:FH 'ls.json'))) }
    'get' { $f = Join-Path $env:FH "get-$($args[1]).json"; if (-not (Test-Path -LiteralPath $f)) { exit 1 }; [Console]::Out.WriteLine([IO.File]::ReadAllText($f)) }
    'send' {
        if ($args -contains '--queue') {
            if (Test-Path -LiteralPath (Join-Path $env:FH 'old')) { [Console]::Out.WriteLine('{"error":{"kind":"usage","message":"unexpected argument ''--queue'' found"}}'); exit 2 }
            [Console]::Out.WriteLine('{"queued":true,"status":"working"}')
        } else { $s = Join-Path $env:FH "status-$($args[4])"; if (-not (Test-Path -LiteralPath $s) -or ([IO.File]::ReadAllText($s)).Trim() -ne 'idle') { exit 1 } }
    }
}
exit 0
"#,
    );
    // shortcut: a .cmd starting PowerShell (as tests/ps had it), not the runner's exe as a fake; upgrade with fake.rs
    let ps = std::env::var_os("SystemRoot").map(|r| Path::new(&r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
    t.w(&t.bin().join("hc.cmd"), format!("@\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{}\" %*\r\n", ps.display(), fh.join("fake.ps1").display()));
    t.env("FH", &fh);
    t.w(&s.join("skills/ts/SKILL.md"), "---\nname: ts\ndescription: d\n---\nx\n");
    t.w(&s.join("mcp/tm.yaml"), "command: echo\nargs: [x]\n");
    for x in [h.join(".codex"), h.join(".omp/agent"), d.clone()] {
        let _ = std::fs::create_dir_all(x);
    }
    let hj = h.display().to_string().replace('\\', "\\\\");
    t.w(& &fh.join("ls.json"),
        format!("{{\"terminals\":[{{\"address\":\"t1\",\"agent\":\"claude-code\",\"cwd\":\"{hj}\",\"state\":\"live\",\"status\":\"idle\"}},{{\"address\":\"t2\",\"agent\":\"codex\",\"cwd\":\"{hj}\",\"state\":\"live\",\"status\":\"working\"}},{{\"address\":\"t3\",\"agent\":\"pi\",\"cwd\":\"{hj}\",\"state\":\"live\",\"status\":\"working\"}},{{\"address\":\"m/t9\",\"agent\":\"claude-code\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"idle\"}}]}}"),
    );
    let pid = std::process::id();
    for a in ["t1", "t2", "t3"] {
        t.w(&fh.join(format!("get-{a}.json")), format!("{{\"address\":\"{a}\",\"pid\":{pid},\"foreground\":{{\"pid\":{pid},\"cwd\":\"{hj}\"}},\"status\":{{\"app\":\"x\",\"state\":\"idle\"}},\"status_ms\":1}}"));
    }
    let log = fh.join("log");
    let logl = |t: &Ctx| -> Vec<String> { t.read(&log).split('\n').filter(|l| !l.is_empty()).map(String::from).collect() };
    let sends = |t: &Ctx, p: &str| logl(t).iter().filter(|l| l.starts_with(p)).count();
    let relq = h.join(".config/agentkit/notes/pending/relaunch");
    t.kit(&["init", &s.to_string_lossy()]);
    t.check("tell: kit init tells no one", logl(t).is_empty(), &[&logl(t).join("|")]);
    let o = t.kit_out(&["add", "skill", "ts", "--json"]);
    let a = agents(o.text());
    let f = |a: &BTreeMap<String, BTreeMap<String, String>>, x: &str, k: &str| a.get(x).and_then(|m| m.get(k)).cloned();
    t.check(
        "tell: kit add skill --json: omp /reload-plugins queued, Claude and Codex see it by themselves; m/t9 (another machine) not there",
        o.rc == 0
            && a.len() == 3
            && f(&a, "t3", "need").as_deref() == Some("reload")
            && truthy(f(&a, "t3", "queued").as_ref())
            && !truthy(f(&a, "t3", "sent").as_ref())
            && f(&a, "t1", "need").as_deref() == Some("none")
            && f(&a, "t2", "need").as_deref() == Some("none"),
        &[&o],
    );
    t.check(
        "tell: hc send --queue --key reload, once",
        sends(t, "send") == 1 && logl(t).iter().any(|l| l == "send --json --queue --key reload t3 /reload-plugins"),
        &[&logl(t).join("|")],
    );
    let _ = std::fs::remove_file(&log);
    let o = t.kit_out(&["add", "mcp", "tm", "--json"]);
    let a = agents(o.text());
    let rl = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    let rls: Vec<String> = objs(&rl, "relaunch").unwrap_or_default().iter().map(|x| format!("{}:{}:{}", x.get("address").cloned().unwrap_or_default(), x.get("tool").cloned().unwrap_or_default(), x.get("what").cloned().unwrap_or_default())).collect();
    t.check(
        "tell: kit add mcp: Claude and Codex need a relaunch; relaunch=auto: not asked, kit status --json lists them; omp /reload-plugins",
        f(&a, "t1", "need").as_deref() == Some("relaunch")
            && f(&a, "t2", "need").as_deref() == Some("relaunch")
            && f(&a, "t3", "need").as_deref() == Some("reload")
            && sends(t, "send") == 1
            && !relq.exists()
            && rls.join(",") == "t1:claude:MCP,t2:codex:MCP",
        &[&o, &rl],
    );
    t.kit(&["pending", "add", "--no-task", "t", "舊的", "--id", "relaunch", "--keep"]);
    t.kit(&["sync"]);
    t.check("tell: kit sync, relaunch=auto: a relaunch question still there taken off", !relq.exists(), &[&t.read(&relq)]);
    let oc = h.join(".config/agentkit/office.conf");
    t.w(&oc, t.read(&oc) + "relaunch=ask\r\n"); // (Add-Content's)
    t.kit_out(&["rm", "mcp", "tm", "--json"]);
    t.kit_out(&["add", "mcp", "tm", "--json"]);
    t.check(
        "tell: relaunch=ask: a kit pending for your OK",
        t.read(&relq).contains("要你同意：重開 2 個 agent（t1 Claude Code、t2 Codex）才讀得到新的MCP"),
        &[&t.read(&relq)],
    );
    let _ = std::fs::remove_file(&log);
    t.w(&fh.join("old"), "");
    t.w(&fh.join("status-t3"), "idle\n");
    let o = t.kit_out(&["rm", "mcp", "tm", "--json"]);
    let a = agents(o.text());
    t.check(
        "tell: an hc without --queue: --if idle to the idle one",
        truthy(f(&a, "t3", "sent").as_ref()) && !truthy(f(&a, "t3", "queued").as_ref()) && sends(t, "send --json --if idle t3 ") == 1,
        &[&o, &logl(t).join("|")],
    );
    let _ = std::fs::remove_file(&log);
    let o = t.kit_out(&["rm", "skill", "ts", "--no-tell", "--json"]);
    t.check(
        "tell: --no-tell: hc not asked, agents []",
        o.rc == 0 && logl(t).is_empty() && objs(o.text(), "agents").unwrap_or_default().is_empty(),
        &[&o],
    );
}
