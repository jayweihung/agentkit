//! kit.yaml compact: N -> Claude, Codex, omp; kit compact ADDRESS queued|sent|done|clear -> kit status --json "compact"
//! (tests/sh/compact.sh, tests/ps/compact.ps1). The sh side's steps (its "sh:" run; the "ps:" run was kit.ps1's) on Linux and
//! macOS, the ps side's own steps on Windows.
use crate::ctx::{json, Ctx};
use std::collections::BTreeMap;

/// grep -qx
fn line(s: &str, l: &str) -> bool {
    s.split('\n').any(|x| x == l)
}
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
/// the array at KEYS of JSON J: each element's leaves (keys below it joined by "."; strings without their quotes), in order
fn objs(j: &str, keys: &[&str]) -> Vec<BTreeMap<String, String>> {
    let Ok(d) = kit_rs::json::Doc::parse(j.as_bytes()) else { return vec![] };
    let mut r: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let mut p: Vec<&str> = l.split('\t').collect();
        let Some(v) = p.pop() else { continue };
        if p.len() > keys.len() && p[..keys.len()] == *keys {
            if let Ok(i) = p[keys.len()].parse::<usize>() {
                r.entry(i).or_default().insert(p[keys.len() + 1..].join("."), uq(v));
            }
        }
    }
    r.into_values().collect()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return win(t);
    }
    // ---------- kit.yaml compact: N -> Claude, Codex, omp compact at N% of the window (kit 0.32.2) ----------
    // omp is a stub here: omp config set / reset write its config.yml.
    let omp = t.bin().join("omp");
    t.w(
        &omp,
        "#!/bin/sh\nf=\"${PI_CODING_AGENT_DIR:-$HOME/.omp/agent}/config.yml\"\n[ \"$1\" = config ] || exit 0\ncase $2 in\n    set) mkdir -p \"${f%/*}\"; printf 'compaction:\\n  thresholdPercent: %s\\n' \"$4\" > \"$f\";;\n    reset) rm -f \"$f\";;\nesac\n",
    );
    t.run("chmod", &["755", &omp.to_string_lossy()]);
    let tag = "sh";
    let s = t.dir().join(format!("src-{tag}"));
    t.set_home(&format!("home-{tag}"));
    let h = t.home();
    for d in [s.join("rules"), h.join(".codex"), h.join(".omp/agent")] {
        let _ = std::fs::create_dir_all(d);
    }
    let ky = s.join("kit.yaml");
    t.w(&ky, "name: c\ncompact: 60\n");
    let ss = s.to_string_lossy().into_owned();
    let (sj, ct, oc) = (h.join(".claude/settings.json"), h.join(".codex/config.toml"), h.join(".omp/agent/config.yml"));
    let env_of = |t: &Ctx| json(&t.read(&sj), "env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE");
    // (jget's text: a string in its quotes)
    let q = |n: &str| n.to_string();
    t.kit(&["init", &ss]);
    t.kit(&["sync"]);
    t.check(
        &format!("{tag}: compact: 60 -> Claude's env, Codex's top-level key, omp's thresholdPercent"),
        env_of(t) == q("60") && line(&t.read(&ct), "model_post_turn_compact_threshold_percent = 60") && line(&t.read(&oc), "  thresholdPercent: 60"),
        &[&t.read(&sj), &t.read(&ct), &t.read(&oc)],
    );
    t.w(&ky, t.read(&ky).replace("compact: 60\n", "compact: 70\n"));
    t.kit(&["sync"]);
    t.check(
        &format!("{tag}: compact: 70 -> all three follow"),
        env_of(t) == q("70") && line(&t.read(&ct), "model_post_turn_compact_threshold_percent = 70") && line(&t.read(&oc), "  thresholdPercent: 70"),
        &[&t.read(&sj), &t.read(&ct), &t.read(&oc)],
    );
    // (#693) Codex, removing the first key under kit's top block, took the block's end out with it
    t.w(&ct, t.read(&ct).replacen("# agentkit:top:end\n\n", "model = \"m\"\n", 1));
    t.w(&ky, t.read(&ky).replace("compact: 70\n", "compact: 80\n"));
    let o = t.kit(&["sync"]);
    let c = t.read(&ct);
    t.check(
        &format!("{tag}: the top block's end gone from Codex's config.toml -> put back, what is under it kept, kit goes on writing it"),
        !o.has("結束標記") && c.starts_with("# agentkit:top:begin (managed by kit, do not edit)\nmodel_post_turn_compact_threshold_percent = 80\n# agentkit:top:end\n\nmodel = \"m\"\n") && c.matches("# agentkit:top:").count() == 2,
        &[&o, &c],
    );
    t.w(&ky, "name: c\n");
    t.kit(&["sync"]);
    t.check(
        &format!("{tag}: compact taken out -> kit takes back what it wrote (Claude's env gone, Codex's line, omp reset)"),
        env_of(t).is_empty() && json(&t.read(&sj), "env").is_empty() && !t.read(&ct).contains("model_post_turn") && !oc.is_file(),
        &[&t.read(&sj), &t.read(&ct)],
    );
    t.kit(&["uninstall"]); // (a fresh start for the next step: your own value)
    t.w(&sj, "{\n  \"env\": {\n    \"CLAUDE_AUTOCOMPACT_PCT_OVERRIDE\": \"50\"\n  }\n}\n");
    t.w(&ky, "name: c\ncompact: 60\n");
    let (o1, o2) = (t.kit(&["init", &ss]), t.kit(&["sync"]));
    let said = [o1.text(), o2.text()].join("\n").split('\n').filter(|l| l.contains("CLAUDE_AUTOCOMPACT_PCT_OVERRIDE（50）")).count();
    let e1 = env_of(t);
    t.w(&ky, "name: c\n");
    t.kit(&["sync"]);
    t.check(
        &format!("{tag}: your own value stays, said once; compact taken out: yours still stays"),
        e1 == q("50") && said == 1 && env_of(t) == q("50"),
        &[&o1, &o2, &e1, &env_of(t)],
    );
    // ---------- kit compact ADDRESS queued|sent|done|clear -> kit status --json "compact" (kit 0.32.4) ----------
    t.kit(&["compact", "home/t1", "queued"]);
    t.kit(&["compact", "t2", "sent"]);
    t.kit(&["compact", "home/t1", "done"]);
    let j = t.kit_out(&["status", "--json", "--fields", "compact"]).text().to_string();
    let c = objs(&j, &["compact"]);
    let mut pairs: Vec<(String, String)> = c.iter().map(|x| (x.get("address").cloned().unwrap_or_default(), x.get("state").cloned().unwrap_or_default())).collect();
    pairs.sort();
    let num = |x: &BTreeMap<String, String>| x.get("at").is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
    t.check(
        &format!("{tag}: kit compact: one row per agent (the last mark wins), kit status --json lists them"),
        pairs == [("home/t1".to_string(), "done".to_string()), ("t2".to_string(), "sent".to_string())] && c.iter().all(num),
        &[&j],
    );
    let cf = h.join(".config/agentkit/compact.tsv");
    t.w(&cf, t.read(&cf) + "old/t9\tdone\t1000\n");
    t.kit(&["compact", "t2", "clear"]);
    let j = t.kit_out(&["status", "--json", "--fields", "compact"]).text().to_string();
    let a: Vec<String> = objs(&j, &["compact"]).iter().map(|x| x.get("address").cloned().unwrap_or_default()).collect();
    t.check(
        &format!("{tag}: kit compact clear takes the row off; older than 30 minutes: not listed and dropped on the next write"),
        a == ["home/t1"] && !t.read(&cf).contains("old/t9"),
        &[&j, &t.read(&cf)],
    );
    let (b1, b2) = (t.kit(&["compact", "a b", "done"]), t.kit(&["compact", "t1", "later"]));
    t.check(&format!("{tag}: kit compact refuses a bad address or state"), b1.rc != 0 && b2.rc != 0, &[&b1, &b2]);
}

/// tests/ps/compact.ps1: compact.tsv as kit compact writes it ("address TAB state TAB when (epoch)", LF, a row an agent, its
/// last mark at the end, rows older than 30 minutes dropped on the next write)
fn win(t: &mut Ctx) {
    let cf = t.home().join(".config/agentkit/compact.tsv");
    let rows = |t: &Ctx| -> String {
        let r: Vec<String> = t
            .read(&cf)
            .split('\n')
            .filter(|l| !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let w = f.get(2).copied().unwrap_or("");
                let ok = w.len() == 10 && w.bytes().all(|c| c.is_ascii_digit());
                format!("{}\t{}{}", f[0], f.get(1).copied().unwrap_or(""), if ok { String::new() } else { format!("\t?{w}") })
            })
            .collect();
        r.join("|")
    };
    let o1 = t.kit(&["compact", "home/t1", "queued"]);
    t.kit(&["compact", "t2", "sent"]);
    let o = t.kit(&["compact", "home/t1", "done"]);
    let r = rows(t);
    t.check(
        "compact: exit 0, says nothing; one row per agent (the last mark wins, moved to the end), LF only",
        o1.rc == 0 && o1.text().is_empty() && o.rc == 0 && r == "t2\tsent|home/t1\tdone" && !t.read(&cf).contains('\r'),
        &[&o1, &o, &r],
    );
    let j = t.kit_out(&["status", "--json", "--fields", "compact"]).text().to_string();
    let c = objs(&j, &["compact"]);
    let st: Vec<String> = c.iter().map(|x| format!("{}={}", x.get("address").cloned().unwrap_or_default(), x.get("state").cloned().unwrap_or_default())).collect();
    let num = |x: &BTreeMap<String, String>| x.get("at").is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
    t.check(
        "compact: kit status --json \"compact\" lists them, at as a number",
        st.join(",") == "t2=sent,home/t1=done" && c.iter().all(num),
        &[&j],
    );
    t.w(&cf, t.read(&cf) + "old/t9\tdone\t1000\n");
    t.kit(&["compact", "t2", "clear"]);
    let r = rows(t);
    let j = t.kit_out(&["status", "--json", "--fields", "compact"]).text().to_string();
    let a: Vec<String> = objs(&j, &["compact"]).iter().map(|x| x.get("address").cloned().unwrap_or_default()).collect();
    t.check(
        "compact clear: the row gone; one older than 30 minutes dropped on that write, not listed",
        r == "home/t1\tdone" && a.join(",") == "home/t1",
        &[&r, &j],
    );
    let before = t.read(&cf);
    let o1 = t.kit(&["compact", "a b", "done"]);
    let o2 = t.kit(&["compact", "t1", "later"]);
    let o = t.kit(&["compact", "t1"]);
    t.check(
        "compact: an address with a space, a state not one of the four, a word missing -> usage, exit 1; compact.tsv untouched",
        o1.rc == 1 && o1.has("用法：kit compact <位址> queued|sent|done|clear") && o2.rc == 1 && o2.has("用法：kit compact") && o.rc == 1 && t.read(&cf) == before,
        &[&o1, &o2, &o],
    );
}
