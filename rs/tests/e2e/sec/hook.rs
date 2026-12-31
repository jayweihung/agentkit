//! kit_version told once, ci-template, kit run (dry run: claude, codex, omp), and the sync Claude's SessionStart hook starts in the
//! background (tests/sh/hook.sh, tests/ps/hook.ps1).
use super::codex::{toml, Tv};
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn jget(f: &Path, path: &str) -> Option<String> {
    let d = kit_rs::json::Doc::parse(&std::fs::read(f).ok()?).ok()?;
    d.get(path.as_bytes(), b"").map(|v| String::from_utf8_lossy(&v).trim_end_matches('\n').to_string())
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
/// the output's lines (a CR at the end off)
fn lines(o: &Out) -> Vec<&str> {
    o.lines().map(|l| l.trim_end_matches('\r')).collect()
}
/// what follows KEY on the first line that starts with it ("" when none)
fn after(o: &Out, key: &str) -> String {
    o.lines().find_map(|l| l.trim_end_matches('\r').strip_prefix(key)).unwrap_or("").to_string()
}
/// lib.ps1's Untoml: a TOML string kit.ps1's way for one argument, read back
fn untoml(v: &str) -> String {
    let v = v.replace("\\\"", "\"");
    let v = v.trim_matches('"');
    let mut o = String::new();
    let mut r = v;
    while let Some(i) = r.find("\\u") {
        o.push_str(&r[..i]);
        match r.get(i + 2..i + 6).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
            Some(c) if r[i + 2..i + 6].bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)) => {
                o.push(c);
                r = &r[i + 6..];
            }
            _ => {
                o.push_str("\\u");
                r = &r[i + 2..];
            }
        }
    }
    o + r
}
/// the folder a kit run's dry run made (its tmp= line)
fn tmp_of(o: &Out) -> PathBuf {
    PathBuf::from(after(o, "tmp="))
}

pub fn run(t: &mut Ctx) {
    let team = t.team();
    let tp = t.dir().join("team");
    t.kit(&["init", &team]);
    t.kit(&["add", "skill", "gerrit-review"]);
    t.kit(&["add", "mcp", "gerrit"]);
    // ---------- kit_version: tell once when the team wants a newer kit ----------
    let ky0 = t.read(&tp.join("kit.yaml"));
    let team_version = |t: &Ctx, v: &str| t.w(&tp.join("kit.yaml"), format!("{}\nkit_version: {v}\n", ky0.trim_end_matches('\n')));
    let kc = t.home().join(".config/agentkit");
    let state_nag = |t: &Ctx| t.read(&kc.join("state.tsv")).lines().filter(|l| l.split('\t').next() == Some("nag")).count();
    team_version(&*t, "9.9.0");
    let o = t.kit(&["sync"]);
    t.check("old kit: sync tells the user", o.has(&format!("團隊要 kit 9.9.0 以上，你的是 {}。請打  kit self-update", t.ver())), &[&o]);
    let (o1, o2) = (t.kit(&["sync"]), t.kit(&["list"]));
    t.check("old kit: told only once", !o1.has("團隊要") && !o2.has("團隊要"), &[&o1, &o2]);
    team_version(&*t, "9.10.1");
    let o = t.kit(&["list"]);
    t.check("team version changed: list tells again (numbers, not text)", o.has("團隊要 kit 9.10.1 以上"), &[&o]);
    // a kit with no VERSION of its own (a dev build): kit-rs given a copy of kit's folder (KIT_RS_LIB; Windows: kit.ps1's)
    let dev = t.dir().join("dev");
    let repo = t.repo();
    if t.win() {
        t.w(&dev.join("windows/kit.ps1"), "");
        t.env("KIT_RS_PS1", dev.join("windows/kit.ps1"));
    } else {
        let du = dev.join("unix");
        std::fs::create_dir_all(&du).unwrap();
        for e in std::fs::read_dir(repo.join("unix")).into_iter().flatten().flatten() {
            if e.path().is_file() {
                let _ = std::fs::copy(e.path(), du.join(e.file_name()));
            }
        }
        t.env("KIT_RS_LIB", &du);
        t.env("KIT_LIB", &du);
    }
    team_version(&*t, "9.6.0");
    let o = t.kit(&["sync"]);
    t.check("dev build (no VERSION) is not told", !o.has("團隊要"), &[&o]);
    t.w(&dev.join("VERSION"), "9.6.0+local\n");
    let o = t.kit(&["sync"]);
    t.check("+build part ignored", !o.has("團隊要"), &[&o]);
    t.w(&dev.join("VERSION"), "9.5.9\n");
    let o = t.kit(&["sync"]);
    t.check("older patch level is told", o.has("團隊要 kit 9.6.0 以上，你的是 9.5.9"), &[&o]);
    t.w(&dev.join("VERSION"), "9.6.0\n");
    t.kit(&["sync"]);
    let n = state_nag(&*t);
    t.check("new enough: note forgotten", n == 0, &[&n]);
    if t.win() {
        t.env("KIT_RS_PS1", repo.join("windows").join("kit.ps1"));
    } else {
        let u = repo.join("unix");
        t.env("KIT_RS_LIB", &u);
        t.env("KIT_LIB", &u);
    }
    // kit_version 9.6.0 stays for the background sync below

    // ---------- ci-template ----------
    let tf = repo.join("templates/gitea-kit-check.yaml");
    let tmpl = t.read(&tf).replace('\r', "");
    let o = t.kit_out(&["ci-template"]);
    t.check("ci-template prints the template", o.text() == tmpl.trim_end_matches('\n') && (!t.win() || o.rc == 0), &[&o]);
    let cf = t.dir().join("ci/.gitea/workflows/kit-check.yaml");
    t.kit_out(&["ci-template", &cf.to_string_lossy()]);
    let same = std::fs::read(&cf).ok() == std::fs::read(&tf).ok() && cf.exists();
    t.check("ci-template writes a file", same, &[&t.read(&cf)]);

    // ---------- run (dry run: show the claude command) ----------
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["run", "gerrit", "--model", "sonnet"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check("run passes --tools", l.contains(&"Read,Grep,Glob"), &[&o]);
    t.check("run with tools.only: only kit's MCP, not the account's connectors (--strict-mcp-config)", l.contains(&"--strict-mcp-config"), &[&o]);
    t.check("run with tools.only: no Claude in Chrome, no easel (Claude Code's own, strict leaves them)", l.contains(&"--no-chrome") && l.contains(&"--disallowedTools=mcp__easel"), &[&o]);
    t.check("run passes deny", l.contains(&"--disallowedTools=mcp__gerrit__submit_change"), &[&o]);
    t.check("run keeps user args", l.contains(&"sonnet"), &[&o]);
    // (#432) the skills in the folder --add-dir names (.kit-run.X where kit run is, or TMPDIR's); the prompt and mcp.json in TMPDIR's
    let sk = PathBuf::from(l.iter().skip_while(|x| **x != "--add-dir").nth(1).copied().unwrap_or(""));
    t.check("run skill in temp dir", sk.join(".claude/skills/gerrit-review/SKILL.md").is_file(), &[&o]);
    let p = t.read(&tmp.join("prompt.md"));
    t.check("run prompt has rule and body", p.contains("Only comment") && p.contains("Gerrit helper") && !p.lines().any(|l| l.starts_with("name:")), &[&p]);
    let m = t.read(&tmp.join("mcp.json"));
    t.check(
        "run mcp json valid",
        kit_rs::json::Doc::parse(m.as_bytes()).is_ok() && m.contains("gerrit-mcp-server") && jget(&tmp.join("mcp.json"), "mcpServers.gerrit.command").as_deref() == Some("\"uvx\""),
        &[&m],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    t.check("run with built-ins in tools.only: no dontAsk (they would run with no prompt)", !l.contains(&"dontAsk"), &[&o]);
    // (#641) all MCP tools in tools.only: the role's other MCP tools are denied, not only the listed ones kept
    let af = tp.join("agents/gerrit.md");
    let a0 = t.read(&af);
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [mcp__gerrit__get_change]"));
    let o = t.kit(&["run", "gerrit"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check(
        "run with only MCP tools in tools.only: dontAsk, allowed = the list + the server's login",
        l.windows(2).any(|w| w == ["--permission-mode", "dontAsk"]) && l.contains(&"--allowedTools=mcp__gerrit__get_change,mcp__gerrit__authenticate,mcp__gerrit__complete_authentication"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    // (#756) a scoped built-in, WebFetch(domain:x): --tools gets its name once, --allowedTools the rule, dontAsk denies other domains
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [mcp__gerrit__get_change, WebFetch(domain:game8.co), WebFetch(domain:example.org)]"));
    let o = t.kit(&["run", "gerrit"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check(
        "run with a scoped built-in in tools.only: --tools has the name once, allowed has the rules, dontAsk",
        l.windows(2).any(|w| w == ["--tools", "mcp__gerrit__get_change,WebFetch"])
            && l.windows(2).any(|w| w == ["--permission-mode", "dontAsk"])
            && l.contains(&"--allowedTools=mcp__gerrit__get_change,WebFetch(domain:game8.co),WebFetch(domain:example.org),mcp__gerrit__authenticate,mcp__gerrit__complete_authentication"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    // a bare built-in next to it: no dontAsk (it would run anywhere with no prompt)
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [Read, WebFetch(domain:game8.co)]"));
    let o = t.kit(&["run", "gerrit"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check("run with a bare built-in beside WebFetch(domain:x): no dontAsk", l.windows(2).any(|w| w == ["--tools", "Read,WebFetch"]) && !l.contains(&"dontAsk"), &[&o]);
    let _ = std::fs::remove_dir_all(&tmp);
    // (#831) MCP tools listed beside a bare built-in: no dontAsk, so Claude asks kit before each tool of that server; a server with
    // none listed is left alone
    t.check("run with no MCP tool in tools.only: no hook for the server's tools", !o.has("mcp-only-hook"), &[&o]);
    // (#1150) web_page's pages are shared by every cell: one that has WebFetch tries that first
    t.check("run with an MCP server and WebFetch: kit is asked before a web_page", o.has(r#"{"matcher":"mcp__.*__web_page","#) && o.has(" web-first-hook"), &[&o]);
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [Read, mcp__gerrit__get_change, mcp__gerrit__list_*]"));
    let o = t.kit(&["run", "gerrit"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    let st = l.iter().skip_while(|x| **x != "--settings").nth(1).copied().unwrap_or("");
    let sf = t.dir().join("only-settings.json");
    t.w(&sf, st);
    t.check(
        "run with MCP tools beside a built-in: a PreToolUse hook on that server's tools, with the list",
        !l.contains(&"dontAsk")
            && !st.contains("web-first-hook")
            && jget(&sf, "permissions.deny").is_some()
            && st.contains("\"hooks\":{\"PreToolUse\":[{\"matcher\":\"mcp__gerrit__.*\",\"hooks\":[{\"type\":\"command\",\"command\":")
            && st.contains(if t.win() { " mcp-only-hook mcp__gerrit__get_change mcp__gerrit__list_*\"" } else { " mcp-only-hook mcp__gerrit__get_change mcp__gerrit__list_* || exit 2\"" }),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    let ask = |name: &str| t.kit_in(name, &["mcp-only-hook", "mcp__gerrit__get_change", "mcp__gerrit__list_*"]);
    for ok in ["get_change", "list_files", "authenticate", "complete_authentication"] {
        let o = ask(&format!("{{\"tool_name\":\"mcp__gerrit__{ok}\",\"tool_input\":{{}}}}"));
        t.check(&format!("mcp-only-hook lets {ok} through"), o.rc == 0 && o.text().is_empty(), &[&o]);
    }
    for (what, j) in [("a tool the server added", "{\"tool_name\":\"mcp__gerrit__get_change_all\"}"), ("no tool name", "{\"tool_input\":{}}"), ("not JSON", "x"), ("nothing", "")] {
        let o = ask(j);
        t.check(&format!("mcp-only-hook denies {what}"), o.rc == 0 && o.has("\"permissionDecision\": \"deny\"") && o.has("tools.only 沒有"), &[&o]);
    }
    // (#1150) one refused once is out of Claude's sight the next time a role with that server is opened; one it lists never is
    let seen = |t: &mut Ctx, only: &str| {
        t.w(&af, a0.replace("only: [Read, Grep, Glob]", &format!("only: [{only}]")));
        let o = t.kit(&["run", "gerrit"]);
        let _ = std::fs::remove_dir_all(tmp_of(&o));
        o
    };
    let ask = |t: &mut Ctx, name: &str| t.kit_in(&format!("{{\"tool_name\":\"{name}\",\"tool_input\":{{}}}}"), &["mcp-only-hook", "mcp__gerrit__get_change"]);
    for x in ["mcp__gerrit__submit_all", "mcp__gerrit__submit_all", "mcp__gerrit__done", "mcp__gerrit__x,Bash", "Bash"] {
        ask(t, x);
    }
    let had = t.read(kc.join("ctx/refused-tools"));
    let (a, b) = (seen(t, "mcp__gerrit__get_change"), seen(t, "mcp__gerrit__get_change, mcp__gerrit__done"));
    let hid = |o: &crate::ctx::Out, x: &str| o.text().split_whitespace().any(|w| w.trim_matches('\'').strip_prefix("--disallowedTools=").is_some_and(|l| l.split(',').any(|y| y == x)));
    t.check(
        "run: a tool the role's tools.only once refused is not shown again, one it lists is",
        had == "mcp__gerrit__get_change_all\nmcp__gerrit__submit_all\nmcp__gerrit__done\n" && (t.win() || hid(&a, "mcp__gerrit__submit_all") && hid(&a, "mcp__gerrit__done") && hid(&b, "mcp__gerrit__submit_all")) && !hid(&b, "mcp__gerrit__done"),
        &[&had, &a, &b],
    );
    // (#1150) another server's tool of a listed one's name: not denied before it was called (auto mode took the one for the other);
    // called, refused by the hook, and out of sight the next time
    let y2 = tp.join("mcp/gerrit2.yaml");
    t.w(&y2, t.read(tp.join("mcp/gerrit.yaml")).replace("name: gerrit\n", "name: gerrit2\n"));
    let two = |t: &mut Ctx| {
        t.w(&af, a0.replace("mcp:    [gerrit]", "mcp:    [gerrit, gerrit2]").replace("only: [Read, Grep, Glob]", "only: [mcp__gerrit__get_change, mcp__gerrit2__show]"));
        let o = t.kit(&["run", "gerrit"]);
        let _ = std::fs::remove_dir_all(tmp_of(&o));
        o
    };
    let a = two(t);
    let k = t.kit_in("{\"tool_name\":\"mcp__gerrit2__get_change\",\"tool_input\":{}}", &["mcp-only-hook", "mcp__gerrit__get_change", "mcp__gerrit2__show"]);
    let b = two(t);
    let _ = std::fs::remove_file(&y2);
    let twin = "mcp__gerrit2__get_change";
    t.check(
        "run: another server's tool of a listed one's name is not denied till it was called once; the call is refused",
        a.has("mcp__gerrit2__show") && !a.has(twin) && k.has("\"permissionDecision\": \"deny\"") && (t.win() || hid(&b, twin)),
        &[&a, &k, &b],
    );
    // (#643) tools.seen_urls: that tool is asked about with the addresses in it
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [WebSearch, mcp__gerrit__get_change, mcp__gerrit__done]\n  seen_urls: [mcp__gerrit__done]"));
    let o = t.kit(&["run", "gerrit"]);
    let tmp = tmp_of(&o);
    t.check("run with tools.seen_urls: the hook is told which tool", o.has(" mcp-only-hook mcp__gerrit__get_change mcp__gerrit__done --seen=mcp__gerrit__done"), &[&o]);
    let _ = std::fs::remove_dir_all(&tmp);
    let c = t.kit(&["check", &team]);
    t.check("check: tools.seen_urls of a listed tool, with WebSearch: nothing said", !c.has("seen_urls"), &[&c]);
    let o = t.kit(&["run", "gerrit", "--tool", "codex"]);
    t.check("run with tools.seen_urls and Codex: refused, Codex asks kit nothing before a call", o.rc != 0 && o.has("tools.seen_urls 只有 Claude 做得到"), &[&o]);
    for (only, seen, want) in [
        ("WebSearch, mcp__gerrit__get_change", "mcp__gerrit__done", "tools.seen_urls 不收 mcp__gerrit__done：tools.only 沒有它"),
        ("mcp__gerrit__done", "mcp__gerrit__done", "tools.seen_urls 不收 mcp__gerrit__done：tools.only 沒有 WebSearch"),
        ("WebSearch, mcp__gerrit__done", "mcp__gerrit__*", "tools.seen_urls 不收 mcp__gerrit__*：只收確切的"),
        ("WebSearch, mcp__other__done", "mcp__other__done", "tools.seen_urls 不收 mcp__other__done：這個角色的 mcp 沒有這個伺服器"),
        ("WebSearch, Read", "Read", "tools.seen_urls 不收 Read：只收確切的"),
    ] {
        t.w(&af, a0.replace("only: [Read, Grep, Glob]", &format!("only: [{only}]\n  seen_urls: [\"{seen}\"]")));
        let o = t.kit(&["run", "gerrit"]);
        let c = t.kit(&["check", &team]);
        t.check(&format!("tools.seen_urls [{seen}] with only [{only}]: kit run refuses, kit check says so"), o.rc != 0 && o.has(want) && !o.has("--settings") && c.has(want), &[&o, &c]);
    }
    let log = t.dir().join("talk.jsonl");
    // one search (its result, and the model's own words after it), and another tool's answer with an address in it
    let talk = [
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"s1","name":"WebSearch","input":{"query":"x"}},{"type":"tool_use","id":"n1","name":"mcp__gerrit__get_change","input":{}}]}}"#,
        r#"{"type":"user","message":{"content":[{"tool_use_id":"s1","type":"tool_result","content":"Links: https://words.org/in-text"}]},"toolUseResult":{"query":"x","results":[{"tool_use_id":"srv1","content":[{"title":"A","url":"https://a.org/notes.pdf"},{"title":"B","url":"https://b.org/書"}]},"see https://summary.org/x"]}}"#,
        r#"{"type":"user","message":{"content":[{"tool_use_id":"n1","type":"tool_result","content":"t"}]},"toolUseResult":{"results":[{"content":[{"title":"C","url":"https://prompt.org/c"}]}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"{\"toolUseResult\":{\"results\":[{\"content\":[{\"url\":\"https://said.org/d\"}]}]}} \"WebSearch\""}]}}"#,
    ]
    .join("\n");
    t.w(&log, &talk);
    let js = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
    let give = |log: &str, result: &str| {
        t.kit_in(
            &format!("{{\"transcript_path\":{},\"tool_name\":\"mcp__gerrit__done\",\"tool_input\":{{\"id\":7,\"role\":\"scout\",\"result\":{}}}}}", js(log), js(result)),
            &["mcp-only-hook", "mcp__gerrit__done", "--seen=mcp__gerrit__done"],
        )
    };
    let lp = log.to_string_lossy().into_owned();
    for (what, r) in [
        ("an address the search gave", r#"{"pages":[{"title":"t","url":"https://a.org/notes.pdf","why":"w"}]}"#),
        ("the same in a fence, its slashes escaped", "```json\n{\"pages\":[{\"url\":\"https:\\/\\/a.org\\/notes.pdf\"}]}\n```"),
        ("one that is not ASCII", r#"[{"url":"https://b.org/書"}]"#),
        ("no address", r#"{"books":[{"title":"t"}]}"#),
        ("words", "nothing found"),
        ("a title that starts with HTTPS:, a \\ before an f in another field", r#"{"pages":[{"title":"HTTPS: how it works","url":"https://a.org/notes.pdf","why":"in C:\\files"}]}"#),
    ] {
        let o = give(&lp, r);
        t.check(&format!("seen: {what}: let through"), o.rc == 0 && o.text().is_empty(), &[&o]);
    }
    let (no, bad) = ("這個沒有：", "交的要是一段正確的 JSON");
    for (what, r, want) in [
        ("the same page with more after it", r#"{"pages":[{"url":"https://a.org/notes.pdf?d=what-I-read"}]}"#, "這個沒有：https://a.org/notes.pdf?d=what-I-read。"),
        ("one good, one not", r#"{"pages":[{"url":"https://a.org/notes.pdf"},{"url":"https://a.org/x"}]}"#, "這個沒有：https://a.org/x。"),
        ("an address with words after it", r#"{"pages":[{"url":"https://a.org/notes.pdf，more"}]}"#, no),
        ("a quote in it", r#"{"pages":[{"url":"https://a.org/notes.pdf\"x"}]}"#, no),
        ("one written in escapes", r#"{"pages":[{"url":"\u0068ttps:\u002f\u002fe.org\/x"}]}"#, "這個沒有：https://e.org/x。"),
        ("one with no scheme", r#"{"pages":[{"url":"//e.org/x"}]}"#, "這個沒有：//e.org/x。"),
        ("one from the search's text only", r#"{"pages":[{"url":"https://words.org/in-text"}]}"#, no),
        ("one from the search's summary only", r#"{"pages":[{"url":"https://summary.org/x"}]}"#, no),
        ("one from another tool", r#"{"pages":[{"url":"https://prompt.org/c"}]}"#, no),
        ("one the model wrote", r#"{"pages":[{"url":"https://said.org/d"}]}"#, no),
        ("one with a backspace escaped in it", r#"{"pages":[{"url":"https://a.org/notes.pd\f"}]}"#, bad),
        ("one with backslashes for slashes", r#"{"pages":[{"url":"\\\\e.org\\x"}]}"#, no),
        ("one slash after the scheme", r#"{"pages":[{"url":"HTTPS:/e.org/x"}]}"#, "這個沒有：HTTPS:/e.org/x。"),
        ("an address as a key", r#"{"https://a.org/notes.pdf":1}"#, bad),
        ("quotes the server would mend", r#"{"pages":[{'url':'https://a.org/notes.pdf'}]}"#, bad),
        ("words before the JSON", r#"Here: {"pages":[{"url":"https://a.org/notes.pdf"}]}"#, bad),
        ("a bare word before it", "\u{feff}{\"a\":1,\"url\":\"https://e.org/x\"}", bad),
    ] {
        let o = give(&lp, r);
        t.check(&format!("seen: {what}: denied"), o.rc == 0 && o.has("\"permissionDecision\": \"deny\"") && o.has(want), &[&o]);
    }
    // an address given as the argument itself, not in a JSON text
    let own = |u: &str| t.kit_in(&format!("{{\"transcript_path\":{},\"tool_name\":\"mcp__gerrit__done\",\"tool_input\":{{\"url\":\"{u}\"}}}}", js(&lp)), &["mcp-only-hook", "mcp__gerrit__done", "--seen=mcp__gerrit__done"]);
    let (o1, o2) = (own("https://a.org/notes.pdf"), own("https://a.org/notes.pd\\f"));
    t.check("seen: an address as the argument itself: let through; with a form feed escaped in it: denied", o1.rc == 0 && o1.text().is_empty() && o2.has("\"permissionDecision\": \"deny\""), &[&o1, &o2]);
    let r = r#"{"pages":[{"url":"https://a.org/notes.pdf"}]}"#;
    for (what, f) in [("no such file", format!("{lp}.gone")), ("no path", String::new())] {
        let o = give(&f, r);
        t.check(&format!("seen: the conversation cannot be read ({what}): denied"), o.has("\"permissionDecision\": \"deny\"") && o.has("讀不到這段對話的紀錄"), &[&o]);
    }
    t.w(&log, talk.lines().next().unwrap());
    let o = give(&lp, r);
    t.check("seen: nothing searched yet: denied", o.has("\"permissionDecision\": \"deny\"") && o.has(no), &[&o]);
    let o = t.kit_in(&format!("{{\"tool_name\":\"mcp__gerrit__get_change\",\"tool_input\":{{\"q\":{}}}}}", js("https://e.org/x")), &["mcp-only-hook", "mcp__gerrit__get_change", "--seen=mcp__gerrit__done"]);
    t.check("seen: another tool of the server: its addresses are not looked at", o.rc == 0 && o.text().is_empty(), &[&o]);
    // (t10v on 937389d4) any other ( ): refused by kit run and kit check, not run in dontAsk
    for bad in ["Bash(*)", "Bash(git status:*)", "Read(//**)", "WebFetch(domain:*)", "WebFetch(domain:a.com,b.com)"] {
        t.w(&af, a0.replace("only: [Read, Grep, Glob]", &format!("only: [mcp__gerrit__get_change, \"{bad}\"]")));
        let o = t.kit(&["run", "gerrit"]);
        let c = t.kit(&["check", &team]);
        t.check(
            &format!("tools.only {bad}: kit run refuses (no claude started), kit check says so"),
            o.rc != 0 && o.has("tools.only 只認 WebFetch(domain:網域)") && !o.has("dontAsk") && c.has("tools.only 只認 WebFetch(domain:網域) 這一種括號寫法"),
            &[&o, &c],
        );
    }
    // (#825, t10v) tools.allow: the exact MCP names go to --allowedTools as they are (auto mode does not judge them)
    t.w(&af, a0.replace("only: [Read, Grep, Glob]", "only: [Read, Grep, Glob]\n  allow: [mcp__gerrit__get_change, mcp__gerrit__list_changes]"));
    // (t10v) the names must be on security/tools-allow.txt in the commit the source's signed approvals give: none signed yet
    let o = t.kit(&["run", "gerrit"]);
    let c = t.kit(&["check", &team]);
    t.check(
        "tools.allow, the source not signed: kit run refuses (no claude started), kit check says so",
        o.rc != 0 && o.has("tools.allow 不收 mcp__gerrit__get_change") && o.has("沒有簽過的核准") && !o.has("--allowedTools") && c.has("沒有簽過的核准"),
        &[&o, &c],
    );
    let lf = tp.join("security/tools-allow.txt");
    t.w(&lf, "# names\n  mcp__gerrit__get_change \r\n\n");
    let signed = t.sign_src(&tp);
    if signed {
        let o = t.kit(&["run", "gerrit"]);
        let c = t.kit(&["check", &team]);
        t.check(
            "tools.allow, a name not on the signed list: refused by run and check",
            o.rc != 0 && o.has("tools.allow 不收 mcp__gerrit__list_changes") && o.has("不在來源簽過的 security/tools-allow.txt") && !o.has("--allowedTools") && c.has("tools.allow 不收 mcp__gerrit__list_changes"),
            &[&o, &c],
        );
        // the working tree's list (and a commit no one signed) do not count
        t.w(&lf, "mcp__gerrit__get_change\nmcp__gerrit__list_changes\n");
        let o1 = t.kit(&["run", "gerrit"]);
        t.git_commit(&tp, "unsigned");
        let o2 = t.kit(&["run", "gerrit"]);
        t.check(
            "tools.allow: the name in the working tree's list, then in a commit not signed: still refused",
            o1.rc != 0 && o1.has("tools.allow 不收 mcp__gerrit__list_changes") && o2.rc != 0 && o2.has("tools.allow 不收 mcp__gerrit__list_changes"),
            &[&o1, &o2],
        );
        t.sign_src(&tp);
    } else {
        t.skip("tools.allow signed list (no ssh-keygen -Y sign here)");
    }
    let o = t.kit(&["run", "gerrit"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check(
        "tools.allow, both names on the signed list: each its own --allowedTools=, nothing else allowed, no dontAsk",
        !signed
            || o.rc == 0
            && l.contains(&"--allowedTools=mcp__gerrit__get_change")
            && l.contains(&"--allowedTools=mcp__gerrit__list_changes")
            && l.iter().filter(|x| x.starts_with("--allowedTools=")).count() == 2
            && !l.contains(&"dontAsk"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    // (#825, t10v) a machine that only checks the signed list (machine.yaml approvals: + signers:, or self_update_approvals: +
    // self_update_signers: as home has): the list from there, kit approve's (state.tsv sign) not there to fall back on
    if signed {
        let (sd, conf) = t.sign_dirs();
        let (m, st) = (conf.join("machine.yaml"), conf.join("state.tsv"));
        let (m0, st0) = (t.read(&m), t.read(&st));
        t.w(&st, st0.lines().filter(|l| !l.starts_with("sign\t")).map(|l| format!("{l}\n")).collect::<String>());
        let (good, other) = (t.signers_file(false), t.signers_file(true));
        for (k, sg) in [("self_update_approvals", "self_update_signers"), ("approvals", "signers")] {
            t.w(&m, format!("{m0}{k}: {}\n{sg}: {}\n", sd.display(), other.display()));
            let o1 = t.kit(&["run", "gerrit"]);
            t.w(&m, format!("{m0}{k}: {}\n{sg}: {}\n", sd.display(), good.display()));
            let o2 = t.kit(&["run", "gerrit"]);
            let l = lines(&o2);
            t.check(
                &format!("tools.allow with machine.yaml {k}: signed by a key {sg} does not have: refused; by its key: both names allowed"),
                o1.rc != 0 && o1.has("沒有簽過的核准") && !o1.has("--allowedTools")
                    && o2.rc == 0 && l.contains(&"--allowedTools=mcp__gerrit__get_change") && l.contains(&"--allowedTools=mcp__gerrit__list_changes"),
                &[&o1, &o2],
            );
            let _ = std::fs::remove_dir_all(tmp_of(&o2));
        }
        t.w(&m, m0);
        t.w(&st, st0);
    }
    // a built-in, a wildcard, a prefix, another server, a name tools.deny has, a server with no tool: refused by run and check
    for (bad, why) in [
        ("Bash", "不收內建工具"),
        ("mcp__gerrit__*", "不收萬用字元"),
        ("mcp__gerrit__get_change(x)", "不收萬用字元"),
        ("mcp__other__get", "沒有這個伺服器"),
        ("mcp__gerrit__", "沒有這個伺服器"),
        ("mcp__gerrit__submit_change", "擋的贏"),
    ] {
        t.w(&af, a0.replace("only: [Read, Grep, Glob]", &format!("only: [Read, Grep, Glob]\n  allow: [mcp__gerrit__get_change, \"{bad}\"]")));
        let o = t.kit(&["run", "gerrit"]);
        let c = t.kit(&["check", &team]);
        t.check(
            &format!("tools.allow {bad}: kit run refuses (no claude started), kit check says so"),
            o.rc != 0 && o.has(&format!("tools.allow 不收 {bad}")) && o.has(why) && !o.has("--allowedTools") && c.has(&format!("tools.allow 不收 {bad}")),
            &[&o, &c],
        );
    }
    t.w(&af, a0);
    // (#570) --disallowedTools takes several values: as its own argument it eats kit run's prompt after it
    let o = t.kit(&["run", "gerrit", "say hi"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    t.check("run with tools.deny and a prompt: no bare --disallowedTools, the prompt is last", !l.contains(&"--disallowedTools") && l.iter().rev().find(|x| !x.starts_with("tmp=")) == Some(&"say hi"), &[&o]);
    let _ = std::fs::remove_dir_all(&tmp);

    let o = t.kit(&["run", "gerrit", "--tool", "codex", "exec"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    let (dev_i, srv) = (after(&o, "developer_instructions="), after(&o, "mcp_servers.gerrit="));
    if !t.win() {
        let sk = format!("{}/skills/gerrit-review/SKILL.md", tmp.display());
        t.check(
            "codex run: instructions have rule, body, skill path",
            dev_i.contains("Only comment") && dev_i.contains("Gerrit helper") && dev_i.contains(&sk),
            &[&dev_i],
        );
        // (python's tomllib before)
        let d = toml(&format!("a = {dev_i}\nb = {srv}\n"));
        let ok = d.is_some_and(|d| d.get(&["b", "command"]).and_then(Tv::s) == Some("uvx") && d.get(&["b", "default_tools_approval_mode"]).and_then(Tv::s) == Some("approve"));
        t.check("codex run: values are valid TOML", ok, &[&dev_i, &srv]);
        t.check(
            "codex run: what kit codex-guard cannot hold back, said",
            o.has("Codex 的 tools.only 只管得到 shell（Bash）和改檔（Edit、Write）：Codex 其他的內建工具照樣能用") && o.has("tools.only 沒有 Bash：Codex 讀檔、找檔也是用 shell，所以在 Codex 裡也不能讀檔"),
            &[&o],
        );
        t.unenv("KIT_DRY_RUN");
        let cx = t.bin().join("codex");
        t.w(&cx, format!("#!/bin/sh\nprintf \"%s|%s\\n\" \"$KIT_CODEX_ONLY\" \"$KIT_CODEX_DENY\" > \"{}/cxenv\"\n", t.dir().display()));
        chmod(&cx, 0o755);
        t.kit(&["run", "gerrit", "--tool", "codex"]);
        let _ = std::fs::remove_file(&cx);
        t.env("KIT_DRY_RUN", "1");
        let e = t.read(&t.dir().join("cxenv"));
        t.check(
            "codex run: the agent's tools.only and tools.deny in that Codex's environment (for kit codex-guard)",
            e.trim_end_matches('\n') == "Read,Grep,Glob|mcp__gerrit__submit_change",
            &[&e],
        );
        t.check("codex run: deny -> disabled_tools", srv.contains("disabled_tools=[\"submit_change\"]"), &[&srv]);
        t.check("codex run: env not expanded", srv.contains("${HOME}/.config/gerrit"), &[&srv]);
    } else {
        // (each argument as Codex gets it: kit-rs.exe starts codex itself, the C runtime's quoting Rust's)
        let (dev_i, srv) = (dev_i.replace("\\\"", "\""), srv.replace("\\\"", "\""));
        let safe = dev_i.len() >= 2 && dev_i.starts_with('"') && dev_i.ends_with('"') && !dev_i[1..dev_i.len() - 1].contains(|c: char| c == '"' || c.is_whitespace());
        t.check("codex run: one safe argument (no space or bare quote)", safe && !srv.is_empty() && !srv.contains(char::is_whitespace), &[&dev_i, &srv]);
        let p = t.read(&tmp.join("prompt.md"));
        t.check("codex run: instructions decode to the prompt", untoml(&dev_i) == p, &[&dev_i, &p]);
        let sk = tmp.join("skills").join("gerrit-review").join("SKILL.md");
        t.check("codex run: instructions list skill path", untoml(&dev_i).contains(&*sk.to_string_lossy()), &[&dev_i]);
        t.check(
            "codex run: deny -> disabled_tools, env kept",
            srv.contains("default_tools_approval_mode=\"approve\"") && srv.contains("disabled_tools=[\"submit_change\"]") && untoml(&srv).contains("${HOME}/.config/gerrit"),
            &[&srv],
        );
    }
    t.check("codex run: warns tools.only, keeps user args", o.has("tools.only") && l.contains(&"exec"), &[&o]);
    let _ = std::fs::remove_dir_all(&tmp);

    let o = t.kit(&["run", "gerrit", "--tool", "omp"]);
    let (l, tmp) = (lines(&o), tmp_of(&o));
    let sk = tmp.join("skills").to_string_lossy().into_owned();
    let sk = if t.win() { sk.replace('\\', "\\\\") } else { sk };
    t.check(
        "omp run: config overlay points at skills",
        t.read(&tmp.join("omp.yml")).contains(&sk) && tmp.join("skills/gerrit-review/SKILL.md").is_file(),
        &[&o, &t.read(&tmp.join("omp.yml"))],
    );
    t.check(
        "omp run: prompt + tools.only as omp's tools (Grep: grep, ast_grep; Glob: glob, find)",
        l.contains(&"--append-system-prompt") && l.contains(&"read,grep,ast_grep,glob,find"),
        &[&o],
    );
    let js = t.read(&tmp.join("kit-tools.js"));
    let line_is = |p: &Path| t.win() || l.contains(&&*p.to_string_lossy());
    t.check(
        "omp run: tools.deny through kit's hook module (--extension)",
        l.contains(&"--extension") && line_is(&tmp.join("kit-tools.js")) && js.contains("const DENY = [\"mcp__gerrit__submit_change\"];") && js.contains("const SYNC = null;") && (t.win() || !o.has("不能禁用")),
        &[&o, &js],
    );
    let pm = tmp.join("omp-plugin/.mcp.json");
    let mcp_ok = if t.win() { t.read(&pm).contains("\"gerrit\"") } else { jget(&pm, "mcpServers.gerrit.command").as_deref() == Some("\"uvx\"") };
    t.check(
        "omp run: the agent's MCP in a plugin folder's .mcp.json (--plugin-dir), nothing to warn",
        l.contains(&"--plugin-dir") && line_is(&tmp.join("omp-plugin")) && mcp_ok && tmp.join("omp-plugin/.claude-plugin/plugin.json").is_file() && !o.has("kit add mcp"),
        &[&o, &t.read(&pm)],
    );
    let _ = std::fs::remove_dir_all(&tmp);
    t.unenv("KIT_DRY_RUN");
    let o = t.kit(&["run", "gerrit", "--tool", "vim"]);
    t.check("run rejects unknown tool", o.rc != 0, &[&o]);

    // ---------- auto sync when Claude starts ----------
    let sj = t.home().join(".claude/settings.json");
    let ss = jget(&sj, "hooks.SessionStart").unwrap_or_default();
    if !t.win() {
        t.check("SessionStart hook added", ss.contains("sync --hook"), &[&ss]);
        let n = ss.lines().filter(|l| l.contains("sync --hook")).count();
        t.check("hook added once", n == 1, &[&ss]);
    }
    let sk = tp.join("skills/gerrit-review/SKILL.md");
    t.w(&sk, t.read(&sk) + "hook change\n");
    let st = Instant::now();
    let o = t.kit(&["sync", "--hook"]);
    let took = st.elapsed();
    // (sh: date +%s, a second at most; Windows: 8 s, starting a process there is slow)
    let max = if t.win() { Duration::from_secs(8) } else { Duration::from_secs(2) };
    t.check("hook returns at once, exit 0", o.rc == 0 && took < max, &[&o, &format!("{took:?}")]);
    // the background sync may not have taken the lock yet, and a busy machine takes a while: wait for it done and logged (60 s at most)
    let logged = |t: &Ctx| t.read(&kc.join("sync.log")).lines().any(|l| l.starts_with("== "));
    for _ in 0..120 {
        if !kc.join("sync.lock").exists() && logged(&*t) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    std::thread::sleep(Duration::from_millis(300));
    let hs = t.home().join(".claude/skills/gerrit-review/SKILL.md");
    t.check(
        "hook synced in the background: what this machine has stays (kit 0.13.0: kit sync typed brings it)",
        !kc.join("sync.lock").exists() && logged(&*t) && !t.read(&hs).contains("hook change"),
        &[&t.read(&kc.join("sync.log"))],
    );
    t.check("hook logs", logged(&*t), &[&t.read(&kc.join("sync.log"))]);
    let n = state_nag(&*t);
    t.check("hook: kit_version not told in the background", !t.read(&kc.join("sync.log")).contains("團隊要") && n == 0, &[&t.read(&kc.join("sync.log")), &n]);
    t.w(&sk, t.read(&sk) + "second change\n");
    t.kit(&["sync", "--hook"]);
    std::thread::sleep(Duration::from_secs(2));
    t.check("hook runs at most every 10 minutes", !t.read(&hs).contains("second change"), &[&t.read(&hs)]);
    let o = t.kit(&["sync"]);
    t.check("hook: kit_version told at the next sync", o.has("團隊要 kit 9.6.0 以上"), &[&o]);
    t.w(&tp.join("kit.yaml"), &ky0);
}
