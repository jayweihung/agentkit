//! (#1186) kit tab wake TAB: a new conversation there, then the line its role's wake: has; nothing sent when it is at work, its
//! role has no such line, or /clear opened no new conversation. A fake hc in sh: unix only.
use crate::ctx::Ctx;

// logs what is sent; /clear to a tab with new-<tab> in $HS puts that session in its tab.tsv (what Claude's SessionStart hook does)
const HC: &str = r##"#!/bin/sh
case "$*" in *--help) echo "usage: --ttl --queue --now"; exit 0;; esac
case "$1" in
    ls) echo '{"terminals": []}';;
    get) cat "$HS/get-$2";;
    send|keys|unqueue) printf '%s\n' "$*" >> "$HS/log"
        case "$*" in *"/clear") for t; do [ -f "$HS/new-$t" ] && { f="$AGENTKIT_CONFIG/tabs/$t/tab.tsv"; sed "s/^session.*/session	$(cat "$HS/new-$t")/" "$f" > "$f.n"; [ -f "$HS/fork-$t" ] && cat "$HS/fork-$t" >> "$f.n"; mv "$f.n" "$f"; }; done;; esac
        case "$*" in "send --json --now $4 "*) if [ -f "$HS/still-$4" ]; then echo '{"status":"idle","turn":3,"started":false}'; else echo '{"status":"idle","turn":3,"started":true}'; fi;; *) echo '{"queued":true}';; esac;;
esac
exit 0
"##;

pub fn run(t: &mut Ctx) {
    if cfg!(windows) {
        return t.skip("unix only (a fake hc in sh)");
    }
    let d = t.dir();
    let (conf, hs, fb) = (d.join("wk/conf"), d.join("wk/hs"), d.join("wk/bin"));
    t.w(&conf.join("machine.yaml"), "name: hm\n");
    t.w(&conf.join("office.conf"), "machine=hm\n");
    t.w(fb.join("hc"), HC);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(fb.join("hc"), std::fs::Permissions::from_mode(0o755));
    }
    t.path_first(&[&fb]);
    t.env("AGENTKIT_CONFIG", conf.as_os_str());
    t.env("HS", hs.as_os_str());
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB"] {
        t.unenv(k);
    }
    // w1 idle, w2 at work, w3's /clear opens nothing, w4's role has no wake:; w5, w6 restarted just then (a new id of a fork: the
    // old id as parent; another program); w7 being restarted
    for (n, st, wake, new) in [("w1", "idle", "wake: 領一句，交回，然後停\n", true), ("w2", "working", "wake: 領一句\n", true), ("w3", "done", "wake: 領一句\n", false), ("w4", "idle", "", true), ("w5", "idle", "wake: 領一句\n", true), ("w6", "idle", "wake: 領一句\n", true), ("w7", "idle", "wake: 領一句\n", true)] {
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\nagent\tchat\n{}session\told-{n}\n", if n == "w6" { "" } else { "pid\t7\n" }));
        t.w(&conf.join(format!("tabs/{n}/agent.md")), format!("---\nname: chat\ntitle: 對話\n{wake}---\n正文\nwake: 不是這一句\n"));
        t.w(hs.join(format!("get-{n}")), format!(r#"{{"state": "live", "status": {{"app": "claude-code", "state": "{st}"}}}}"#));
        if new {
            t.w(hs.join(format!("new-{n}")), "new-1");
        }
    }
    t.w(hs.join("fork-w5"), "parent\told-w5\n");
    t.w(hs.join("fork-w6"), "pid\t8\n");
    std::fs::create_dir_all(conf.join("relaunch/w7.lock")).unwrap();
    let go = |t: &Ctx, a: &[&str]| {
        t.w(hs.join("log"), "");
        let o = t.kit(&[&["tab", "wake"], a].concat());
        (o, t.read(hs.join("log")))
    };
    let (o1, l1) = go(t, &["w1"]);
    // the words of a send, and when it was woken: 15:45:38.120
    let at = |l: &str| -> Option<String> {
        let x = l.strip_prefix("send --queue --key kit-wake --ttl 5 w1 /clear\nsend --json --now w1 領一句，交回，然後停（")?.strip_suffix(" 叫醒）\n")?;
        let shape: String = x.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        (shape == "00:00:00.000").then(|| x.to_string())
    };
    t.check("wake: kit tab wake: /clear first, then the role's own line as it is and when, no more", o1.rc == 0 && at(&l1).is_some(), &[&o1, &l1]);
    t.w(&conf.join("tabs/w1/tab.tsv"), "tool\tclaude\nagent\tchat\npid\t7\nsession\told-w1\n");
    let (o1b, l1b) = go(t, &["w1"]);
    t.check("wake: a second one at once: not the same words again (Claude drops those)", o1b.rc == 0 && at(&l1b).is_some() && at(&l1b) != at(&l1), &[&o1b, &l1, &l1b]);
    t.w(&conf.join("tabs/w1/tab.tsv"), "tool\tclaude\nagent\tchat\npid\t7\nsession\told-w1\n");
    t.w(hs.join("still-w1"), "");
    let (o1c, l1c) = go(t, &["w1"]);
    t.check("wake: the words started no turn: exit 5, said", o1c.rc == 5 && at(&l1c).is_some() && o1c.text().contains("沒開始做"), &[&o1c, &l1c]);
    let (o2, l2) = go(t, &["w2"]);
    t.check("wake: one at work: exit 5, nothing sent", o2.rc == 5 && l2.is_empty(), &[&o2, &l2]);
    let (o3, l3) = go(t, &["w3"]);
    t.check(
        "wake: /clear opened no new conversation: exit 5, the line not sent, the /clear taken back",
        o3.rc == 5 && l3 == "send --queue --key kit-wake --ttl 5 w3 /clear\nunqueue w3 --key kit-wake\n",
        &[&o3, &l3],
    );
    let (o4, l4) = go(t, &["w4"]);
    t.check("wake: a role with no wake: in its front matter: exit 1, nothing sent", o4.rc == 1 && l4.is_empty() && o4.text().contains("沒寫 wake:"), &[&o4, &l4]);
    let (o5, l5) = go(t, &["w1", "別的話"]);
    t.check("wake: no words of the caller's", o5.rc == 1 && l5.is_empty(), &[&o5, &l5]);
    for (n, what) in [("w5", "a fork (the old words with it)"), ("w6", "another program")] {
        let (o, l) = go(t, &[n]);
        t.check(&format!("wake: a new id, but {what}: exit 5, the line not sent"), o.rc == 5 && l == format!("send --queue --key kit-wake --ttl 5 {n} /clear\n"), &[&o, &l]);
    }
    let (o7, l7) = go(t, &["w7"]);
    t.check("wake: one being restarted: exit 5, nothing sent", o7.rc == 5 && l7.is_empty(), &[&o7, &l7]);
    // w3 at Claude's list of background sessions (the patrol's mark, just now)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    t.w(conf.join("relaunch/.view-w3"), now.to_string());
    let (o8, l8) = go(t, &["w3"]);
    t.check("wake: one at Claude's list of background sessions: exit 5, nothing sent", o8.rc == 5 && l8.is_empty(), &[&o8, &l8]);
    // a line that would not be typed as words: not woken, and kit check says so
    let lib = d.join("wk/lib");
    t.w(lib.join("kit.yaml"), "name: wk\n");
    let long = format!("wake: {}\n", "字".repeat(101));
    for (i, (w, why)) in [
        ("wake: /compact\n", "第一個字不能是"),
        ("wake: \"!ls\"\n", "第一個字不能是"),
        ("wake: \"# 記住\"\n", "第一個字不能是"),
        ("wake: \"@a.md\"\n", "第一個字不能是"),
        ("wake: \"&領一句\"\n", "第一個字不能是"),
        ("wake: [領一句]\n", "不能是清單"),
        ("wake: 領\u{202e}一句\n", "看不見"),
        (long.as_str(), "最長 300 bytes"),
    ]
    .into_iter()
    .enumerate()
    {
        let md = format!("---\nname: chat\ndescription: c\n{w}---\n正文\n");
        t.w(&conf.join("tabs/w1/agent.md"), &md);
        t.w(&lib.join("agents/chat.md"), &md);
        let (o, l) = go(t, &["w1"]);
        let c = t.kit(&["check", &lib.to_string_lossy()]);
        t.check(
            &format!("wake: a wake: that is no plain line ({}): not woken, kit check says why", i + 1),
            o.rc == 1 && l.is_empty() && o.text().contains(why) && c.rc != 0 && c.lines().any(|x| x.contains("agents/chat.md: wake: ") && x.contains(why)),
            &[&o, &l, &c],
        );
    }
    t.w(&lib.join("agents/chat.md"), "---\nname: chat\ndescription: c\nwake: 領一句，交回，然後停\n---\n正文\n");
    let c = t.kit(&["check", &lib.to_string_lossy()]);
    t.check("wake: kit check: a plain line is fine", c.rc == 0, &[&c]);
    let log = t.read(conf.join("wake.tsv"));
    let got: Vec<String> = log.lines().take(10).map(|l| l.split('\t').skip(1).collect::<Vec<_>>().join(" ")).collect();
    t.check("wake: each call a line in wake.tsv: when, the cell, who, how it went", got == ["w1 - 0", "w1 - 0", "w1 - 5", "w2 - 5", "w3 - 5", "w4 - 1", "w5 - 5", "w6 - 5", "w7 - 5", "w3 - 5"] && !log.contains("領一句"), &[&log]);
}
