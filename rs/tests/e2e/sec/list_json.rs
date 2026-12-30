//! kit list --json (for programs), kit describe, kit status --json, list --json --dir / --pid, kit sync's commit-msg hook
//! (tests/sh/list-json.sh, tests/ps/list-json.ps1). Linux and macOS: list-json.sh's steps; Windows: list-json.ps1's.
#[path = "../jdoc.rs"]
mod jdoc;
use jdoc::{chmod, jget, kit_err, symlink, wx, J};
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// git hash-object of TEXT, its first 12
fn ghash(text: &str) -> String {
    let h = kit_rs::sha::sha1(&[format!("blob {}\0", text.len()).as_bytes(), text.as_bytes()].concat());
    h.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_string()
}
/// every file under D (links not followed) with its size, time and bytes, in name order; Windows: not PowerShell's caches
fn snap(d: &Path) -> Vec<(PathBuf, u64, Option<SystemTime>, Vec<u8>)> {
    let mut v = Vec::new();
    let mut st = vec![d.to_path_buf()];
    while let Some(x) = st.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            let n = s(&p).replace('\\', "/");
            if cfg!(windows) && (n.contains("/.cache/") || n.contains("/.local/") || n.contains("/AppData/Local/Microsoft/Windows/PowerShell/") || n.ends_with("/.cache") || n.ends_with("/.local")) {
                continue;
            }
            if m.is_dir() {
                st.push(p);
            } else if m.is_file() {
                v.push((p.clone(), m.len(), m.modified().ok(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
/// grep -c: the lines with all of these, in this order
fn count(text: &str, parts: &[&str]) -> usize {
    text.lines().filter(|l| in_order(l, parts)).count()
}
fn in_order(l: &str, parts: &[&str]) -> bool {
    let mut r = l;
    parts.iter().all(|p| match r.find(p) {
        Some(i) => {
            r = &r[i + p.len()..];
            true
        }
        None => false,
    })
}
/// a run of ASCII digits at the start of X: the rest after it (None: none there)
fn digits(x: &str) -> Option<&str> {
    let n = x.bytes().take_while(u8::is_ascii_digit).count();
    (n > 0).then(|| &x[n..])
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

/// the start both had (what the old one-file run had done before it)
fn start(t: &Ctx, team: &Path) {
    t.kit(&["init", &s(team)]);
    t.kit(&["add", "skill", "gerrit-review"]);
    t.kit(&["add", "mcp", "gerrit"]);
    t.kit(&["rm", "skill", "gerrit-workflow"]);
    t.w(&team.join("skills/team-build/SKILL.md"), "---\nname: team-build\ndescription: b\n---\nx\n");
    t.kit(&["sync"]);
    t.w(&team.join("skills/quote/SKILL.md"), "---\nname: quote\ndescription: 中文 \"引號\" \\ 和\ttab\n---\nx\n");
}
const ITEMS: [&str; 4] = [
    "{\"kind\": \"rule\", \"name\": \"security\", \"status\": \"required\", \"new\": false, \"changed\": false, \"source\": \"team\", \"description\": \"\", \"path\": ",
    "{\"kind\": \"skill\", \"name\": \"gerrit-review\", \"status\": \"used\", \"new\": false, \"changed\": false, \"source\": \"team\", \"description\": \"review a change\", \"path\": ",
    "{\"kind\": \"skill\", \"name\": \"gerrit-workflow\", \"status\": \"unused\", \"new\": false, \"changed\": false, \"source\": \"third-party\", \"description\": \"upstream\", \"path\": ",
    "{\"kind\": \"agent\", \"name\": \"gerrit\", \"status\": \"agent\", \"new\": false, \"changed\": false, \"source\": \"team\", \"description\": \"Gerrit helper\", \"path\": ",
];
const QUOTE: &str = "{\"kind\": \"skill\", \"name\": \"quote\", \"status\": \"unused\", \"new\": true, \"changed\": false, \"source\": \"team\", \"description\": \"中文 \\\"引號\\\" \\\\ 和\\ttab\", \"path\": ";
const HEADED: &str = "{\"kind\": \"rule\", \"name\": \"headed\", \"status\": \"unused\", \"new\": true, \"changed\": false, \"source\": \"team\", \"description\": \"標題 one\", \"path\": ";
const STATUS_USAGE: &str = "{\"error\": {\"code\": \"usage\", \"message\": \"用法：kit status --json [--fields self,approvals,pending,tasks,office,channels,sources,answered,relaunch,compact,cells] [--lite] [--since-hash 上次的 hash] [--with patrol,mine] [--gzip]\"}}";

fn unix(t: &mut Ctx) {
    let (d, team, home) = (t.dir(), PathBuf::from(t.team()), t.home());
    let (ts, tp) = (s(&team), d.join("third-party"));
    start(t, &team);
    let lo = t.kit(&["list", "--json"]);
    let lj = lo.text().to_string();
    t.w(&d.join("list.json"), format!("{lj}\n"));
    t.check("list --json: exit 0, valid JSON", lo.rc == 0 && J::parse(&lj).is_some(), &[&lo]);
    t.check(
        "list --json: version and source",
        jget(d.join("list.json"), "kit", '.') == Some(format!("\"{}\"", t.ver())) && lj.contains(&format!("{{\"name\": \"team\", \"source\": \"{ts}\", \"dir\": \"{ts}\", \"push\": \"pr\", \"changed\": [], \"dirty_since\": null}}")),
        &[&lo],
    );
    t.check("list --json: required, used, unused", ITEMS[..3].iter().all(|i| lj.contains(i)), &[&lo]);
    t.check("list --json: agent with its description", lj.contains(ITEMS[3]), &[&lo]);
    t.check("list --json: new item, text escaped (UTF-8 kept)", lj.contains(QUOTE), &[&lo]);
    t.w(&team.join("rules/headed.md"), "note\r\n# 標題 one\r\n# second\r\n");
    let o = t.kit(&["list", "--json"]);
    t.check("list --json: a rule says its first # heading (CRLF too)", o.has(HEADED), &[&o]);
    std::fs::remove_file(team.join("rules/headed.md")).unwrap();
    // kit describe: Chinese descriptions for the panel, in the source's descriptions-zh.txt, kept until the description changes
    let o = t.kit(&["describe", "--todo"]);
    t.check(
        "describe --todo: English descriptions without a Chinese one, not the Chinese ones",
        o.rc == 0 && o.lines().any(|l| l == "skill:gerrit-workflow\tupstream") && !o.lines().any(|l| l.starts_with("skill:quote\t")),
        &[&o],
    );
    let o = t.kit(&["describe", "skill", "gerrit-workflow", "上游\t的\n說明"]);
    let dz = tp.join("descriptions-zh.txt");
    let z = t.read(&dz);
    t.check(
        "describe: written in the source that has it, one line (tabs, line breaks made spaces)",
        o.rc == 0 && z.trim_end_matches('\n') == format!("skill:gerrit-workflow\t{}\t上游 的 說明", ghash("upstream")),
        &[&o, &z],
    );
    t.kit(&["describe", "skill", "gerrit-workflow", "上游的說明"]);
    let (l, todo) = (t.kit(&["list", "--json"]), t.kit(&["describe", "--todo"]));
    t.check(
        "describe: again replaces its line; list --json has description_zh; --todo no longer lists it",
        t.read(&dz).lines().count() == 1 && l.has("\"description\": \"upstream\", \"description_zh\": \"上游的說明\", \"path\": ") && !todo.has("gerrit-workflow"),
        &[&l, &todo],
    );
    let gw = tp.join("skills/gerrit-workflow/SKILL.md");
    let gwo = t.read(&gw);
    t.w(&gw, gwo.replace("\ndescription: upstream\n", "\ndescription: upstream v2\n"));
    let (l, todo) = (t.kit(&["list", "--json"]), t.kit(&["describe", "--todo"]));
    t.check(
        "describe: a changed description is not shown in Chinese until translated again",
        !l.has("description_zh") && todo.lines().any(|x| x == "skill:gerrit-workflow\tupstream v2"),
        &[&l, &todo],
    );
    t.w(&gw, &gwo);
    t.w(&team.join("descriptions-zh.txt"), format!("skill:gerrit-review\t{}\t審查\nskill:quote\tffffffffffff\t舊的\n", ghash("review a change")));
    t.w(&dz, format!("skill:gerrit-workflow\t{}\t上游\n", ghash("upstream")));
    let o = t.kit(&["list", "--json"]);
    t.check(
        "list --json: each item its own Chinese line (two sources, a stale one between)",
        o.has("\"description\": \"review a change\", \"description_zh\": \"審查\", \"path\": ") && o.has("\"description\": \"upstream\", \"description_zh\": \"上游\", \"path\": ") && count(o.text(), &["description_zh"]) == 2,
        &[&o],
    );
    std::fs::remove_file(team.join("descriptions-zh.txt")).unwrap();
    std::fs::remove_file(&dz).unwrap();
    let o = t.kit(&["describe", "skill", "nope", "x"]);
    let o2 = t.kit(&["describe", "skill", "gerrit-workflow", "  "]);
    t.check("describe: unknown item or no text refused", o.rc != 0 && o.has("找不到 skill:nope") && o2.rc != 0 && !dz.exists(), &[&o, &o2]);
    t.w(&team.join("agents/crlf.md"), "---\r\nname: crlf\r\ndescription: Written on Windows\r\n---\r\nx\r\n"); // CRLF line ends
    let o = t.kit_out(&["list", "--json"]);
    t.check("list --json: an agent written with CRLF has its description too", count(o.text(), &["\"name\": \"crlf\",", "\"description\": \"Written on Windows\""]) > 0, &[&o]);
    std::fs::remove_file(team.join("agents/crlf.md")).unwrap();
    t.check(
        "list --json: tools and no version wanted",
        lj.lines().any(|l| l.starts_with("  \"tools\": [\"claude\"")) && jget(d.join("list.json"), "kit_version_wanted", '.').as_deref() == Some("\"\""),
        &[&lo],
    );
    let o = t.kit_out(&["list", "--json"]);
    t.check("list --json does not mark items seen", count(o.text(), &["\"new\": true"]) == 1, &[&o]);
    // ---------- list --json --fields, the cache (kit 0.32.1, api 1.48) ----------
    let lf = t.kit(&["list", "--json", "--fields", "summary,items.kind,items.name"]);
    let item_line = |l: &str, kind: Option<&str>| {
        l.strip_prefix("    {\"kind\": \"").is_some_and(|r| kind.map_or(true, |k| r.starts_with(&format!("{k}\", "))) && (r.contains("\"status\": \"used\"") || r.contains("\"status\": \"required\"") || kind.is_none() && r.contains("\"status\": ")))
    };
    let ru = lj.lines().filter(|l| item_line(l, Some("rule"))).count();
    let su = lj.lines().filter(|l| item_line(l, Some("skill"))).count();
    let ni = lj.lines().filter(|l| l.starts_with("    {\"kind\": ") && l.contains("\"status\": ")).count();
    let sum_ok = lf.lines().any(|l| {
        l.strip_prefix(&format!("  \"summary\": {{\"user\": null, \"agent\": null, \"used\": {{\"rule\": {ru}, \"skill\": {su}, \"mcp\": "))
            .and_then(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix("}, \"new\": {\"rule\": "))
            .is_some_and(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(", \"skill\": 1, "))
    });
    let short = lf
        .lines()
        .filter(|l| {
            l.strip_prefix("    {\"kind\": \"").and_then(|r| r.split_once("\", \"name\": \"")).is_some_and(|(k, r)| {
                !k.is_empty() && k.bytes().all(|c| c.is_ascii_lowercase()) && {
                    let r = r.strip_suffix(',').unwrap_or(r);
                    r.strip_suffix("\"}").is_some_and(|n| !n.contains('"'))
                }
            })
        })
        .count();
    t.check(
        "list --json --fields: kit, summary (used and new by kind), items with only those fields, the same items",
        lf.rc == 0 && J::parse(lf.text()).is_some() && sum_ok && short == ni && J::parse(lf.text()).and_then(|j| j.get("kit").cloned()) == J::parse(&lj).and_then(|j| j.get("kit").cloned()) && !lf.has("\"sources\""),
        &[&lf, &ru, &su, &ni, &short],
    );
    let o = t.kit(&["list", "--json", "--fields", "items,nope"]);
    t.check("list --json --fields: a block not known: usage", o.rc != 0 && o.has("沒有這一塊：nope"), &[&o]);
    t.w(&team.join("rules/zz-cache.md"), "# 快取\n");
    let a = count(t.kit_out(&["list", "--json"]).text(), &["\"name\": \"zz-cache\""]);
    std::fs::remove_file(team.join("rules/zz-cache.md")).unwrap();
    let b = count(t.kit_out(&["list", "--json"]).text(), &["\"name\": \"zz-cache\""]);
    let o = t.kit_out(&["list", "--json"]);
    t.check("list --json: from its cache, but a file of a source added, removed: seen", a == 1 && b == 0 && o.text() == lj, &[&a, &b, &o]);
    if t.run("id", &["-u"]).text() != "0" {
        // (root writes in any folder)
        let cd = home.join(".config/agentkit/cache");
        for e in std::fs::read_dir(&cd).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("list-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
        chmod(&cd, 0o555);
        let s0 = std::time::Instant::now();
        let o = t.kit_out(&["list", "--json"]);
        let took = s0.elapsed().as_secs();
        chmod(&cd, 0o755);
        let kept = std::fs::read_dir(&cd).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("list-"));
        t.check(
            "list --json: a cache folder it cannot write: worked out at once, the same, nothing kept (no wait on a lock it cannot make)",
            o.rc == 0 && took < 30 && o.text() == lj && !kept,
            &[&o, &(took as usize)],
        );
    }
    // (#492, t10v on bdea87e) another machine's kit list (HC_PEER, a far agent's chip): answered, nothing kept, here's kept
    // (its --dir could be any folder there, a cache file each)
    let cd = home.join(".config/agentkit/cache");
    let lists = || std::fs::read_dir(&cd).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("list-")).count();
    for e in std::fs::read_dir(&cd).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("list-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let far_dir = d.to_string_lossy().to_string();
    t.env("HC_PEER", "far1");
    let o = t.kit_out(&["list", "--json", "--dir", &far_dir]);
    t.unenv("HC_PEER");
    let n_far = lists();
    let o2 = t.kit_out(&["list", "--json", "--dir", &far_dir]);
    t.check(
        "list --json from another machine (HC_PEER): answered, no cache/list-* kept; the same from here keeps one",
        o.rc == 0 && o.has("\"items\"") && n_far == 0 && o2.rc == 0 && lists() > 0,
        &[&o, &n_far, &o2],
    );
    let o = t.kit(&["list", "--bad"]);
    t.check("list with a wrong option: usage", o.rc != 0 && o.has("kit list [--json"), &[&o]);
    // changed: what kit push would send, per source (files) and per item (a skill: any file in its folder)
    t.git(&team, &["init", "-q"]);
    t.git_commit(&team, "init");
    // status --json (a panel: which kit, api and commits this account uses; read only): team is a git repo now, third-party not
    let snap0 = snap(&home);
    let (so, err) = kit_err(t, &["status", "--json"]);
    let sj = so.text().to_string();
    t.check("status --json: exit 0, valid JSON, nothing on stderr", so.rc == 0 && J::parse(&sj).is_some() && err.is_empty(), &[&so, &err]);
    let api = t.kit(&["api"]);
    let sjv = J::parse(&sj);
    let g = |k: &str| sjv.as_ref().and_then(|j| j.get(k)).map(J::compact);
    let user = t.run("id", &["-un"]);
    let at_ok = sj.lines().any(|l| l.strip_prefix("  \"at\": ").and_then(|r| r.strip_suffix(',')).is_some_and(|n| n.len() == 10 && n.bytes().all(|c| c.is_ascii_digit())));
    t.check(
        "status --json: kit, api, user, at",
        g("kit") == Some(format!("\"{}\"", t.ver())) && g("api") == Some(format!("\"{}\"", api.text())) && g("user") == Some(format!("\"{}\"", user.text())) && at_ok,
        &[&so, &api, &user],
    );
    let has_line = |l: &str| sj.lines().any(|x| x == l);
    t.check(
        "status --json: no self (kit not installed from a clone), no approvals, nothing pending",
        has_line("  \"self\": null,") && has_line("  \"approvals\": null,") && has_line("  \"pending\": [],"),
        &[&so],
    );
    let head = t.git(&team, &["rev-parse", "HEAD"]);
    let tps = s(&tp);
    let tail: Vec<&str> = sj.lines().rev().take(7).collect::<Vec<_>>().into_iter().rev().collect();
    t.check(
        "status --json: a git source has its commit, a folder that is not git null",
        has_line(&format!("    {{\"name\": \"team\", \"source\": \"{ts}\", \"dir\": \"{ts}\", \"commit\": \"{head}\", \"approved\": null}},"))
            && has_line(&format!("    {{\"name\": \"third-party\", \"source\": \"{tps}\", \"dir\": \"{tps}\", \"commit\": null, \"approved\": null}}"))
            && tail.join("\n") == "  ],\n  \"answered\": [],\n  \"hold\": null,\n  \"relaunch\": [],\n  \"compact\": [],\n  \"cells\": []\n}",
        &[&so],
    );
    t.check("status --json writes nothing (state.tsv and the rest of HOME the same)", snap(&home) == snap0, &[]);
    t.env("AGENTKIT_CONFIG", d.join("noconf"));
    let o = t.kit_out(&["status", "--json"]);
    t.unenv("AGENTKIT_CONFIG");
    let hl = |l: &str| o.lines().any(|x| x == l);
    t.check(
        "status --json before kit init: exit 0, sources [], approvals null",
        o.rc == 0 && hl("  \"sources\": [],") && hl("  \"answered\": [],") && hl("  \"relaunch\": [],") && hl("  \"compact\": [],") && hl("  \"cells\": []") && hl("  \"approvals\": null,") && !d.join("noconf").exists(),
        &[&o],
    );
    let o = t.kit_out(&["status"]);
    t.check("status without --json: usage error as JSON", o.rc != 0 && o.text() == STATUS_USAGE, &[&o]);
    let add = |f: &str, x: &str| t.w(&team.join(f), t.read(&team.join(f)) + x);
    add("skills/quote/SKILL.md", "more\n");
    t.w(&team.join("skills/gerrit-review/notes.md"), "x\n");
    add("rules/security.md", "y\n");
    t.w(&team.join("README.md"), "z\n");
    let o = t.kit_out(&["list", "--json"]);
    t.check(
        "list --json: changed files of a source (only what kit push sends)",
        o.has("\"push\": \"pr\", \"changed\": [\"rules/security.md\", \"skills/quote/SKILL.md\", \"skills/gerrit-review/notes.md\"], \"dirty_since\": "),
        &[&o],
    );
    t.check(
        "list --json: changed items (a skill by any file in its folder), the rest not",
        o.has("\"name\": \"security\", \"status\": \"required\", \"new\": false, \"changed\": true,")
            && o.has("\"name\": \"quote\", \"status\": \"unused\", \"new\": true, \"changed\": true,")
            && o.has("\"name\": \"gerrit-review\", \"status\": \"used\", \"new\": false, \"changed\": true,")
            && o.has("\"name\": \"gerrit\", \"status\": \"agent\", \"new\": false, \"changed\": false,"),
        &[&o],
    );
    t.git(&team, &["checkout", "-q", "--", "."]);
    let _ = std::fs::remove_file(team.join("skills/gerrit-review/notes.md"));
    let _ = std::fs::remove_file(team.join("README.md"));
    std::fs::remove_dir_all(team.join(".git")).unwrap();
    // --dir: what an agent started in a folder reads besides kit's (the panel follows the agent you click)
    let (pu, pp) = (d.join("proj"), d.join("proj/sub"));
    let (pus, pps) = (s(&pu), s(&pp));
    t.w(&pu.join("CLAUDE.md"), "# Project rules\nx\n");
    t.w(&pu.join("AGENTS.md"), "# For codex\n");
    t.w(&pp.join("CLAUDE.md"), "no heading\n");
    t.w(&pp.join(".claude/rules/r1.md"), "# Rule one\n");
    t.w(&pp.join(".claude/skills/pskill/SKILL.md"), "---\nname: pskill\ndescription: project skill\n---\nx\n");
    t.w(&home.join(".claude/skills/mine/SKILL.md"), "---\nname: mine\ndescription: my own\n---\nx\n");
    t.w(&pp.join(".mcp.json"), "{\"mcpServers\": {\"pm\": {\"command\": \"x\"}}}\n");
    // what Codex and omp read there too: .agents/skills, the nearest .omp (its RULES.md, skills), mcp.json, .codex/config.toml
    t.w(&pu.join(".agents/skills/ask/SKILL.md"), "---\nname: ask\ndescription: agents skill\n---\nx\n");
    t.w(&pp.join(".omp/skills/os/SKILL.md"), "---\nname: os\ndescription: omp skill\n---\nx\n");
    t.w(&pp.join(".omp/RULES.md"), "# Sticky\n");
    t.w(&pu.join(".omp/RULES.md"), "# Far\n");
    t.w(&pp.join("mcp.json"), "{\"mcpServers\": {\"om\": {\"command\": \"x\"}}}\n");
    t.w(&pp.join(".codex/config.toml"), "[mcp_servers.cx]\ncommand = \"x\"\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.kitone]\ncommand = \"y\"\n# agentkit:end\n");
    let cj = home.join(".claude.json");
    let bak = std::fs::read(&cj).unwrap();
    std::fs::write(d.join("cj.bak"), &bak).unwrap();
    let mut doc = kit_rs::json::Doc::parse(&bak).unwrap();
    doc.apply_ops(format!("set\tprojects|{pps}|mcpServers|lm\t{{\"command\": \"y\"}}\nset\tmcpServers|um\t{{\"command\": \"z\"}}\n").as_bytes(), b"|").unwrap();
    std::fs::write(&cj, doc.to_bytes()).unwrap();
    let me = std::process::id().to_string(); // (sh's $$: the process kit's walk up stops at, KIT_PROC_TOP)
    let hs = s(&home);
    let o = t.kit(&["list", "--json", "--dir", &pps, "--pid", &me]);
    t.check(
        "list --json --dir: valid JSON, the folder, no other user",
        o.rc == 0 && J::parse(o.text()).is_some() && o.has(&format!("\"here\": {{\"dir\": \"{pps}\", \"user\": null, \"agent\": null, \"folder\": {{\"dir\": \"{pps}\", \"why\": \"\", \"items\": [], \"agent\": null, \"plugins\": []}}, \"items\": [")),
        &[&o],
    );
    t.check(
        "list --json --dir: rules here and above, AGENTS.md for codex/omp",
        o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"rule\", \"name\": \"CLAUDE.md\", \"path\": \"{pps}/CLAUDE.md\", \"tools\": \"claude omp\", \"description\": \"\"}}"))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"rule\", \"name\": \".claude/rules/r1.md\", \"path\": \"{pps}/.claude/rules/r1.md\", \"tools\": \"claude\", \"description\": \"Rule one\"}}"))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"rule\", \"name\": \"{pus}/CLAUDE.md\", \"path\": \"{pus}/CLAUDE.md\", \"tools\": \"claude\", \"description\": \"Project rules\"}}"))
            && o.has(&format!("\"name\": \"{pus}/AGENTS.md\", \"path\": \"{pus}/AGENTS.md\", \"tools\": \"codex omp\"")),
        &[&o],
    );
    t.check(
        "list --json --dir: project skill, .mcp.json and local MCP",
        o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"skill\", \"name\": \"pskill\", \"path\": \"{pps}/.claude/skills/pskill/SKILL.md\", \"tools\": \"claude omp\", \"description\": \"project skill\"}}"))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"mcp\", \"name\": \"pm\", \"path\": \"{pps}/.mcp.json\""))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"mcp\", \"name\": \"lm\", \"path\": \"{hs}/.claude.json\"")),
        &[&o],
    );
    t.check(
        "list --json --dir: omp reads one file per folder level (CLAUDE.md here, AGENTS.md above), .agents/skills for Codex and omp",
        o.has(&format!("\"name\": \"{pus}/CLAUDE.md\", \"path\": \"{pus}/CLAUDE.md\", \"tools\": \"claude\","))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"skill\", \"name\": \"ask\", \"path\": \"{pus}/.agents/skills/ask/SKILL.md\", \"tools\": \"codex omp\", \"description\": \"agents skill\"}}")),
        &[&o],
    );
    t.check(
        "list --json --dir: the nearest .omp only (its RULES.md and skills), not one farther up",
        o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"rule\", \"name\": \".omp/RULES.md\", \"path\": \"{pps}/.omp/RULES.md\", \"tools\": \"omp\", \"description\": \"Sticky\"}}"))
            && o.has(&format!("{{\"scope\": \"dir\", \"kind\": \"skill\", \"name\": \"os\", \"path\": \"{pps}/.omp/skills/os/SKILL.md\", \"tools\": \"omp\","))
            && !o.has(&format!("{pus}/.omp/RULES.md")),
        &[&o],
    );
    t.check(
        "list --json --dir: MCP omp reads (.mcp.json, mcp.json) and Codex's .codex/config.toml, not kit's block there",
        o.has(&format!("\"name\": \"pm\", \"path\": \"{pps}/.mcp.json\", \"tools\": \"claude omp\""))
            && o.has(&format!("\"name\": \"om\", \"path\": \"{pps}/mcp.json\", \"tools\": \"omp\""))
            && o.has(&format!("\"name\": \"cx\", \"path\": \"{pps}/.codex/config.toml\", \"tools\": \"codex omp\""))
            && !o.has("kitone"),
        &[&o],
    );
    t.check(
        "list --json --dir: this account's own skill and MCP, not kit's",
        o.has("{\"scope\": \"user\", \"kind\": \"skill\", \"name\": \"mine\"")
            && o.has("{\"scope\": \"user\", \"kind\": \"mcp\", \"name\": \"um\"")
            && !o.has("\"scope\": \"user\", \"kind\": \"skill\", \"name\": \"gerrit-review\"")
            && !o.has("\"scope\": \"user\", \"kind\": \"mcp\", \"name\": \"gerrit\""),
        &[&o],
    );
    let o = t.kit(&["list", "--json", "--dir", &s(&d.join("nope"))]);
    t.check(
        "list --json --dir: a folder that is not there",
        o.has(&format!("\"here\": {{\"dir\": \"{}\", \"user\": null, \"agent\": null, \"error\": \"找不到這個資料夾\", \"items\": []}}", s(&d.join("nope")))),
        &[&o],
    );
    let o = t.kit(&["list", "--json", "--pid", "x"]);
    t.check("list --json --pid: numbers only", o.rc != 0 && o.has("數字"), &[&o]);
    let rund = home.join(".config/agentkit/run");
    t.w(&rund.join(&me), "gerrit\n");
    let mut ch = std::process::Command::new("true").spawn().unwrap();
    let dp = ch.id().to_string();
    let _ = ch.wait();
    t.w(&rund.join(&dp), "gone\n");
    let o = t.kit(&["list", "--json", "--dir", &pps, "--pid", &me]);
    t.check(
        "list --json --pid: the agent kit run started there",
        o.has(&format!("\"user\": null, \"agent\": {{\"name\": \"gerrit\", \"source\": \"team\", \"rules\": [\"gerrit-flow\"], \"skills\": [\"gerrit-review\"], \"mcp\": [\"gerrit\"], \"plugins\": []}}, \"folder\": {{\"dir\": \"{pps}\", \"why\": \"\", \"items\": [], \"agent\": null, \"plugins\": []}}, \"items\": [")),
        &[&o],
    );
    t.check("list --json --pid: the marker of a kit run that ended is dropped", !rund.join(&dp).exists() && rund.join(&me).exists(), &[]);
    std::fs::remove_file(rund.join(&me)).unwrap();
    // macOS shows a ps that is ending as "(ps)", run as root (setuid): not an agent run as root; a root sudo under it is
    let fps = d.join("fakeps");
    wx(t, &fps.join("ps"), "#!/bin/sh\n/bin/ps \"$@\"; case \"$*\" in *user=*) printf \"root 999998 %s %s\\n\" \"$FAKE_TOP\" \"$FAKE_COMM\";; esac\n");
    let path0 = std::env::join_paths([t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap();
    let with = |first: &Path| std::env::join_paths(std::iter::once(first.to_path_buf()).chain(std::env::split_paths(&path0))).unwrap();
    t.env("PATH", with(&fps));
    t.env("FAKE_TOP", &me);
    t.env("FAKE_COMM", "(ps)");
    let o = t.kit(&["list", "--json", "--dir", &pps, "--pid", &me]);
    t.check("list --json --pid: a ps ending under it, (ps), is not another user", o.has("\"user\": null"), &[&o]);
    t.env("FAKE_COMM", "sudo");
    let o = t.kit(&["list", "--json", "--dir", &pps, "--pid", &me]);
    t.check("list --json --pid: a sudo under it is", o.has("\"user\": \"root\""), &[&o]);
    t.unenv("FAKE_TOP");
    t.unenv("FAKE_COMM");
    let fb = d.join("fakebin");
    wx(t, &fb.join("claude"), "#!/bin/sh\n\"$FAKE_KIT\" list --json --dir \"$PWD\" --pid $PPID > \"$FAKE_OUT\" 2>&1\n");
    t.env("PATH", with(&fb));
    t.env("FAKE_KIT", t.kit_sh());
    t.env("FAKE_OUT", d.join("fake.json"));
    let o = t.kit(&["run", "gerrit"]);
    t.env("PATH", &path0);
    t.unenv("FAKE_KIT");
    t.unenv("FAKE_OUT");
    let fj = t.read(&d.join("fake.json"));
    let left = std::fs::read_dir(&rund).into_iter().flatten().count();
    t.check(
        "kit run: the agent in the pane is known while it runs, the marker goes after",
        o.rc == 0 && fj.contains("\"agent\": {\"name\": \"gerrit\", \"source\": \"team\",") && left == 0,
        &[&o, &fj],
    );
    std::fs::write(&cj, &bak).unwrap();
    std::fs::remove_dir_all(&pu).unwrap();
    std::fs::remove_dir_all(home.join(".claude/skills/mine")).unwrap();

    // ---------- kit sync: the commit-msg hook (kit task check-commit) in each channel repo here (kit 0.32.1, api 1.49) ----------
    let (hk, pl, kb) = (home.join("src/hooked"), home.join("src/plain"), d.join("kbin"));
    std::fs::create_dir_all(&hk).unwrap();
    std::fs::create_dir_all(&pl).unwrap();
    std::fs::create_dir_all(&kb).unwrap();
    t.git(&hk, &["init", "-q"]);
    t.git(&pl, &["init", "-q"]);
    symlink(t.kit_rs(), kb.join("kit")); // (the hook runs kit from PATH: the kit-rs under test)
    let bl = d.join("before.log");
    wx(t, &hk.join(".git/hooks/commit-msg"), &format!("#!/bin/sh\necho before >> \"{}\"\n", s(&bl)));
    let oc = home.join(".config/agentkit/office.conf");
    t.w(&oc, t.read(&oc) + "channel.hk.repos=hooked,plain,gone\nchannel.hk.agents=t3\n");
    t.kit(&["sync"]);
    t.kit(&["sync"]);
    let hooks = hk.join(".git/hooks");
    t.git(&hk, &["config", "user.email", "t@example.com"]);
    t.git(&hk, &["config", "user.name", "t"]);
    t.env("PATH", with(&kb));
    t.cd(&hk);
    let c1 = t.run("git", &["commit", "-q", "--allow-empty", "-m", "沒有卡"]);
    t.env("KIT_CI", "1");
    let c2 = t.run("git", &["commit", "-q", "--allow-empty", "-m", "CI 的"]);
    let first = |f: &Path| t.read(f).lines().next().unwrap_or("").starts_with("# kit: commit-msg") || t.read(f).lines().any(|l| l.starts_with("# kit: commit-msg"));
    t.check(
        "kit sync: the commit-msg hook in each channel repo here (one there before: commit-msg.pre-kit, run first; not again); a commit without Task: refused, said how; KIT_CI=1: let through",
        first(&hooks.join("commit-msg"))
            && t.read(&hooks.join("commit-msg.pre-kit")).contains("before")
            && !hooks.join("commit-msg.pre-kit.pre-kit").exists()
            && first(&pl.join(".git/hooks/commit-msg"))
            && c1.rc != 0
            && c1.has("沒有對到任務卡")
            && c1.has("Task: N")
            && t.read(&bl).lines().filter(|l| l.contains("before")).count() == 2
            && c2.rc == 0,
        &[&c1, &c2, &t.read(&hooks.join("commit-msg"))],
    );
    let y = {
        let a = t.run("date", &["-v-1d", "+%Y-%m-%d"]);
        if a.rc == 0 {
            a.text().to_string()
        } else {
            t.run("date", &["-d", "yesterday", "+%Y-%m-%d"]).text().to_string()
        }
    };
    t.env("GIT_AUTHOR_DATE", format!("{y} 12:00"));
    t.env("GIT_COMMITTER_DATE", format!("{y} 12:00"));
    t.run("git", &["commit", "-q", "--allow-empty", "-m", "昨天", "-m", "Task: 3"]);
    t.run("git", &["commit", "-q", "--allow-empty", "-m", "昨天"]);
    for k in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE", "KIT_CI"] {
        t.unenv(k);
    }
    t.env("PATH", &path0);
    t.cd(&d);
    let (o, tx) = (t.kit_out(&["office", "report", "--json"]), t.kit_out(&["office", "report"]));
    t.check(
        "office report: yesterday's commits that name a card, each channel repo here",
        o.has("\"commits\": [{\"repo\": \"hooked\", \"task\": 1, \"all\": 2}, {\"repo\": \"plain\", \"task\": 0, \"all\": 0}]") && tx.lines().any(|l| l == "昨天的 commit 有對到任務卡：hooked 1/2、plain 0/0"),
        &[&o, &tx],
    );
}

fn win(t: &mut Ctx) {
    let (d, team, h) = (t.dir(), PathBuf::from(t.team()), t.home());
    let tp = d.join("third-party");
    start(t, &team);
    let lo = t.kit(&["list", "--json"]);
    let lj = lo.text().to_string();
    let lf = d.join("list.json");
    t.w(&lf, format!("{lj}\n"));
    let team_j = s(&team).replace('\\', "\\\\");
    t.check("list --json: exit 0, valid JSON", lo.rc == 0 && jget(&lf, "kit", '.').is_some(), &[&lo]);
    t.check(
        "list --json: version and source",
        jget(&lf, "kit", '.') == Some(format!("\"{}\"", t.ver())) && lj.contains(&format!("{{\"name\": \"team\", \"source\": \"{team_j}\", \"dir\": \"{team_j}\", \"push\": \"pr\", \"changed\": [], \"dirty_since\": null}}")),
        &[&lo],
    );
    t.check("list --json: required, used, unused", ITEMS[..3].iter().all(|i| lj.contains(i)), &[&lo]);
    t.check("list --json: agent with its description", lj.contains(ITEMS[3]), &[&lo]);
    t.check("list --json: new item, text escaped (UTF-8 kept)", lj.contains(QUOTE), &[&lo]);
    t.check(
        "list --json: tools (Claude only here), no version wanted",
        lj.contains("\n  \"tools\": [\"claude\"],\n") && jget(&lf, "kit_version_wanted", '.').as_deref() == Some("\"\""),
        &[&lo],
    );
    t.w(&team.join("rules/headed.md"), "note\r\n# 標題 one\r\n# second\r\n");
    let o = t.kit(&["list", "--json"]);
    t.check("list --json: a rule says its first # heading (CRLF too)", o.has(HEADED), &[&o]);
    let _ = std::fs::remove_file(team.join("rules/headed.md"));
    // kit describe: Chinese descriptions for the panel, in the source's descriptions-zh.txt, kept until the description changes
    let o = t.kit(&["describe", "--todo"]);
    t.check(
        "describe --todo: English descriptions without a Chinese one, not the Chinese ones",
        o.rc == 0 && o.text().split('\n').any(|l| l == "skill:gerrit-workflow\tupstream") && !o.lines().any(|l| l.starts_with("skill:quote\t")),
        &[&o],
    );
    let o = t.kit(&["describe", "skill", "gerrit-workflow", "上游\t的\n說明"]);
    let dz = tp.join("descriptions-zh.txt");
    let z = t.read(&dz);
    t.check(
        "describe: written in the source that has it, one line (tabs, line breaks made spaces)",
        o.rc == 0 && z == "skill:gerrit-workflow\t2a767e25cb57\t上游 的 說明\n",
        &[&o, &z],
    );
    t.kit(&["describe", "skill", "gerrit-workflow", "上游的說明"]);
    let o = t.kit(&["list", "--json"]);
    t.check(
        "describe: again replaces its line; list --json has description_zh",
        t.read(&dz).split('\n').filter(|l| !l.is_empty()).count() == 1 && o.has("\"description\": \"upstream\", \"description_zh\": \"上游的說明\", \"path\": "),
        &[&o],
    );
    let o = t.kit(&["describe", "--todo"]);
    t.check("describe: --todo no longer lists it", !o.has("gerrit-workflow"), &[&o]);
    let gw = tp.join("skills/gerrit-workflow/SKILL.md");
    let gwo = t.read(&gw);
    t.w(&gw, gwo.replace("description: upstream", "description: upstream v2"));
    let lz = t.kit(&["list", "--json"]);
    let o = t.kit(&["describe", "--todo"]);
    t.check(
        "describe: a changed description is not shown in Chinese until translated again",
        !lz.has("description_zh") && o.text().split('\n').any(|l| l == "skill:gerrit-workflow\tupstream v2"),
        &[&lz, &o],
    );
    t.w(&gw, &gwo);
    let _ = std::fs::remove_file(&dz);
    let o = t.kit(&["describe", "skill", "nope", "x"]);
    t.check("describe: unknown item refused", o.rc != 0 && o.has("找不到 skill:nope"), &[&o]);
    let o = t.kit(&["describe", "skill", "gerrit-workflow", "  "]);
    t.check("describe: no text refused, nothing written", o.rc != 0 && !dz.exists(), &[&o]);
    let o = t.kit(&["list", "--json"]);
    t.check("list --json does not mark items seen", o.text().matches("\"new\": true").count() == 1, &[&o]);
    let o = t.kit(&["list", "--bad"]);
    t.check("list with a wrong option: usage", o.rc != 0 && o.has("kit list [--json"), &[&o]);
    let _ = std::fs::remove_dir_all(team.join("skills/quote"));

    // ---------- status --json (a panel: which kit, api and commits this account uses; read only) ----------
    t.git(&team, &["init", "-q"]);
    t.git_commit(&team, "init");
    let head = t.git(&team, &["rev-parse", "HEAD"]);
    let tp_j = s(&tp).replace('\\', "\\\\");
    let api = t.kit(&["api"]);
    let snap0 = snap(&h);
    let so = t.kit_out(&["status", "--json"]);
    let sj = so.text().to_string();
    let sf = d.join("status.json");
    t.w(&sf, format!("{sj}\n"));
    t.check("status --json: exit 0, valid JSON", so.rc == 0 && jget(&sf, "kit", '.').is_some(), &[&so]);
    let user = std::env::var("USERNAME").unwrap_or_default();
    let at_ok = sj.split('\n').any(|l| l.strip_prefix("  \"at\": ").and_then(|r| r.strip_suffix(',')).and_then(digits).is_some_and(str::is_empty) && l.len() == "  \"at\": ".len() + 10 + 1);
    t.check(
        "status --json: kit, api, user, at",
        jget(&sf, "kit", '.') == Some(format!("\"{}\"", t.ver())) && jget(&sf, "api", '.') == Some(format!("\"{}\"", api.text())) && jget(&sf, "user", '.') == Some(format!("\"{user}\"")) && at_ok,
        &[&so, &api],
    );
    t.check("status --json: no self (kit not installed from a clone), no approvals", sj.contains("\n  \"self\": null,\n  \"approvals\": null,\n"), &[&so]);
    t.check(
        "status --json: a git source has its commit, a folder that is not git null",
        sj.ends_with(&format!(
            "\n    {{\"name\": \"team\", \"source\": \"{team_j}\", \"dir\": \"{team_j}\", \"commit\": \"{head}\", \"approved\": null}},\n    {{\"name\": \"third-party\", \"source\": \"{tp_j}\", \"dir\": \"{tp_j}\", \"commit\": null, \"approved\": null}}\n  ],\n  \"answered\": [],\n  \"hold\": null,\n  \"relaunch\": [],\n  \"compact\": [],\n  \"cells\": []\n}}"
        )),
        &[&so],
    );
    t.check("status --json writes nothing", snap(&h) == snap0, &[]);
    t.env("AGENTKIT_CONFIG", d.join("noconf"));
    let o = t.kit_out(&["status", "--json"]);
    t.check(
        "status --json before kit init: exit 0, sources [], approvals null, nothing pending",
        o.rc == 0
            && o.has("\n  \"approvals\": null,\n  \"pending\": [],\n  \"tasks\": [],\n  \"office\": {\"boss\": \"boss\", \"tab\": null},\n  \"channels\": [],\n  \"claude_accounts\": [")
            && o.text().ends_with("\n  \"claude_left\": [],\n  \"sources\": [],\n  \"answered\": [],\n  \"hold\": null,\n  \"relaunch\": [],\n  \"compact\": [],\n  \"cells\": []\n}")
            && !d.join("noconf").exists(),
        &[&o],
    );
    let ac = d.join("apconf");
    t.w(&ac.join("machine.yaml"), t.read(&h.join(".config/agentkit/machine.yaml")) + &format!("approvals: https://gitea.example/acme/approvals.git\nsigners: {}/allowed_signers\n", s(&d)));
    t.env("AGENTKIT_CONFIG", &ac);
    let o = t.kit(&["status", "--json"]);
    t.check(
        "status --json with approvals but no clone of them here yet: not valid, nothing approved, nothing fetched",
        o.rc == 0
            && !o.has("不支援")
            && o.has("\n  \"approvals\": {\"serial\": null, \"used\": null, \"valid\": false},\n")
            && o.has(&format!("\"commit\": \"{head}\", \"approved\": null}}"))
            && !h.join("agentkit/.approvals").exists(),
        &[&o],
    );
    t.unenv("AGENTKIT_CONFIG");
    let o = t.kit_out(&["status"]);
    t.check("status without --json: usage error as JSON", o.rc != 0 && o.text() == STATUS_USAGE, &[&o]);
    let _ = std::fs::remove_dir_all(team.join(".git"));
}
