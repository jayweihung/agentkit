//! tab, agents, agent, describe, new (mcp --config too), tools, outdated, channel's words on Windows (tests/ps/win-same-d.ps1;
//! #291 D1): kit-rs.exe's alone, never a 3. An input it does not take (a \ in a name, a folder where a file goes): exit 1, said,
//! nothing written.
use crate::ctx::{Ctx, Out};
use std::path::Path;

/// S is P all through: § in P one digit or more, … anything (also nothing), the rest as it is
pub fn like(s: &str, p: &str) -> bool {
    let Some(c) = p.chars().next() else { return s.is_empty() };
    let r = &p[c.len_utf8()..];
    match c {
        '…' => s.char_indices().map(|(i, _)| i).chain([s.len()]).any(|i| like(&s[i..], r)),
        '§' => (1..=s.bytes().take_while(u8::is_ascii_digit).count()).any(|n| like(&s[n..], r)),
        _ => s.strip_prefix(c).is_some_and(|s| like(s, r)),
    }
}
/// what kit-rs.exe's alone said: not a 3, OK
pub fn own(t: &mut Ctx, label: &str, o: &Out, ok: bool) {
    t.check(&format!("kit-rs.exe's own: {label}"), o.rc != 3 && ok, &[o]);
}
/// the kit-rs.exe run here is this commit's (else red, not skipped: kit.cmd has nothing else for these once kit.ps1 goes)
pub fn this_commit(t: &mut Ctx) {
    let (repo, o) = (t.repo(), t.kit(&["--commit"]));
    let h = t.git(&repo, &["rev-parse", "HEAD"]);
    t.check("kit-rs.exe of this commit there (KIT_RS)", !h.is_empty() && o.text() == h, &[&o, &h]);
}
fn odd(o: &Out, code: &str) -> bool {
    o.rc == 1 && o.has(&format!("看不懂這個輸入（{code}），什麼都沒改"))
}

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    assert!(like_works());
    let (team, c) = (t.dir().join("team"), t.home().join(".config/agentkit"));
    let s = t.team();
    t.kit(&["init", &s]);
    this_commit(t);
    let v = t.ver();
    let kit = format!("\"kit\": \"{v}\"");
    let api = "\"api\": \"§.§\"";

    // ---------- tab ----------
    let o = t.kit_out(&["tab", "list", "--json"]);
    own(t, "tab list --json, none", &o, o.rc == 0 && like(o.text(), &format!("{{{kit}, {api}, \"tabs\": []}}")));
    let pj = t.dir().join("proj");
    t.w(&pj.join(".agentkit"), "skill:gerrit-workflow\n");
    std::fs::create_dir_all(pj.join("sub")).unwrap();
    let sub = pj.join("sub").display().to_string();
    t.w(&c.join("tabs/t5/tab.tsv"), &format!("tool\tclaude\nagent\tgerrit\ndir\t{sub}\nmade\t1700000000\npid\t999999\nitem\tskill\tgerrit-review\tagent\n"));
    let o = t.kit_out(&["tab", "list", "--json"]);
    let ok = o.rc == 0 && o.has("{\"tab\": \"t5\", \"tool\": \"claude\", \"agent\": \"gerrit\", \"dir\": ") && o.has("\"made\": 1700000000, \"live\": false, \"items\": 1}");
    own(t, "tab list --json, one", &o, ok);
    let o = t.kit(&["tab", "list"]);
    own(t, "tab list (text)", &o, o.rc == 0 && o.text() == format!("t5\tclaude\tgerrit\t{sub}\t1 項（沒在跑）"));
    let o = t.kit_out(&["tab", "show", "t5", "--json"]);
    let ok = o.rc == 0 && like(o.text(), &format!("{{{kit}, {api}, \"tab\": \"t5\"…\"folder\": {{\"dir\": \"…\\\\proj\", \"items\": [{{\"kind\": \"skill\", \"name\": \"gerrit-workflow\"}}]}}…"));
    own(t, "tab show --json: the folder's own found above its folder (a Windows path)", &o, ok);
    let o = t.kit(&["tab", "show", "t5"]);
    let ok = o.rc == 0 && o.lines().any(|l| l.ends_with("\\proj 的（kit add --dir 改）：")) && o.has("  skill:gerrit-workflow") && o.has("分頁 t5：claude，從 agent gerrit 開，在 ");
    own(t, "tab show (text)", &o, ok);
    let gone = t.dir().join("nowhere").display().to_string();
    t.w(&c.join("tabs/t6/tab.tsv"), &format!("tool\tcodex\ndir\t{gone}\n"));
    let o = t.kit_out(&["tab", "show", "t6", "--json"]);
    own(t, "tab show: its folder gone, no folder's own", &o, o.rc == 0 && o.has("\"folder\": {\"dir\": null, \"items\": []}"));
    let o = t.kit(&["tab", "list", "--bogus"]);
    own(t, "tab list a word it does not take", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit tab "));
    let o = t.kit(&["tab", "bind", "a\\b", "--tab", "t9"]);
    own(t, "tab bind a \\ in the agent's name", &o, o.rc == 1 && o.text() == "kit: 找不到 agent a\\b（打 kit agents 看有哪些）" && !c.join("tabs/t9").exists());
    t.env("AGENTKIT_CONFIG", t.dir().join("noinit"));
    let o = t.kit(&["tab", "list"]);
    own(t, "tab list, kit not set up", &o, o.rc == 1 && o.text() == "kit: 還沒設定：先打  kit init <網址或資料夾>");
    let o = t.kit_out(&["tab", "list", "--json"]);
    own(t, "tab list --json, kit not set up", &o, o.rc == 1 && o.text() == "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}");
    t.unenv("AGENTKIT_CONFIG");

    // ---------- agents, agent ----------
    // (the odd inputs below: exit 1, said in kit-rs.exe's own words, nothing written)
    let o = t.kit_out(&["agents", "--json"]);
    let ok = o.rc == 0 && o.text().starts_with(&format!("{{\n  {kit},\n  \"tools\": [\"claude\"")) && o.has("{\"name\": \"gerrit\", \"description\": \"Gerrit helper\", \"source\": \"team\"");
    own(t, "agents --json", &o, ok);
    let o = t.kit_out(&["agents", "--open", "--json"]);
    own(t, "agents --open --json", &o, o.rc == 0 && o.text().starts_with('{'));
    let g = team.join("agents/gerrit.md");
    let g0 = t.read(&g);
    let o = t.kit(&["agent", "gerrit", "add", "skill", "x\\y"]);
    let ok = o.rc == 1 && o.text() == "kit: 找不到 skill:x\\y（kit 的來源裡沒有）" && t.read(&g) == g0;
    own(t, "agent add skill: a \\ in its name, not taken", &o, ok);
    let o = t.kit(&["agent", "gerrit", "add", "skill", "gerrit-workflow"]);
    let ok = o.rc == 0 && o.has("agent gerrit：加上 skill:gerrit-workflow") && t.read(&g).contains("skills: [gerrit-review, gerrit-workflow]");
    own(t, "agent add skill (written)", &o, ok);
    t.w(&g, &g0);

    // ---------- describe ----------
    let dz = team.join("descriptions-zh.txt");
    let o = t.kit(&["describe", "skill", "gerrit-review", "審查一個變更"]);
    let z = t.read(&dz);
    let f: Vec<&str> = z.split('\t').collect();
    let ok = o.rc == 0 && o.text().starts_with("已寫好 skill:gerrit-review 的中文說明") && matches!(f[..], ["skill:gerrit-review", h, "審查一個變更\n"] if !h.is_empty());
    own(t, "describe (written)", &o, ok);
    let _ = std::fs::remove_file(&dz);
    std::fs::create_dir(&dz).unwrap();
    let o = t.kit(&["describe", "skill", "gerrit-review", "x"]);
    let ok = o.rc == 1 && o.text().starts_with("kit: ") && o.text().ends_with("\\descriptions-zh.txt 不是檔案，或讀不到") && std::fs::read_dir(&dz).unwrap().count() == 0;
    own(t, "describe: descriptions-zh.txt a folder, not taken", &o, ok);
    std::fs::remove_dir(&dz).unwrap();
    let o = t.kit(&["describe", "--todo"]);
    own(t, "describe --todo", &o, o.rc == 0 && o.has("skill:gerrit-review\treview a change"));

    // ---------- new mcp --config ----------
    let hdr = "# 用 kit new mcp --config 從貼上的設定建立。${名字} 是環境變數：值不放在這裡，每台電腦自己設定。";
    let at = |n: &str| t.dir().join(n).display().to_string();
    let (pj, pt, pl, bad) = (at("p.json"), at("p.txt"), at("p.toml"), at("bad.toml"));
    let mcp = |n: &str| team.join("mcp").join(n);
    t.w(Path::new(&pj), r#"{"mcpServers": {"zz": {"command": "npx", "args": ["-y", "@scope/pkg@1.2.3"], "env": {"API_KEY": "sk-abcdefgh12345"}}}}"#);
    let zy = format!("{hdr}\n# 要先設定的環境變數：API_KEY\ncommand: npx\nargs:\n  - -y\n  - \"@scope/pkg@1.2.3\"\nenv:\n  API_KEY: ${{API_KEY}}\n");
    let o = t.kit_out(&["new", "mcp", "--config", &pj, "--to", "team", "--look"]);
    let zj = zy.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    let ok = o.rc == 0
        && o.text().starts_with("{\"name\": \"zz\", \"source\": \"team\", ")
        && o.has(&format!("\"exists\": false, \"type\": \"stdio\", \"yaml\": \"{zj}\""))
        && o.has(r#""secrets": [{"where": "env.API_KEY", "var": "API_KEY"}], "vars": ["API_KEY"], "requires": ["node"], "packages": [{"kind": "npm", "package": "@scope/pkg", "version": "1.2.3", "bad": ""}], "warnings": []}"#)
        && !mcp("zz.yaml").exists();
    own(t, "new mcp --config --look (JSON)", &o, ok);
    let o = t.kit(&["new", "mcp", "--config", &pj, "--to", "team"]);
    let ok = o.rc == 0 && o.has("（在 team）") && o.has("  env.API_KEY 像是密碼或 token：檔案裡寫成 ${API_KEY}（值沒有寫進去）") && o.has("  套件 @scope/pkg 固定在 1.2.3 版。") && t.read(&mcp("zz.yaml")) == zy;
    own(t, "new mcp --config (JSON, written)", &o, ok);
    let o = t.kit(&["new", "mcp", "--config", &pj, "--to", "team"]);
    own(t, "new mcp --config: one already there", &o, o.rc == 1 && o.has("已經有 mcp:zz"));
    let _ = std::fs::remove_file(mcp("zz.yaml"));
    t.w(Path::new(&pt), "claude mcp add yy -e TOKEN=ghp_abcdefgh12345678 -- uvx yy-server==0.3.0\n");
    let o = t.kit(&["new", "mcp", "--config", &pt, "--to", "team"]);
    let ok = o.rc == 0 && t.read(&mcp("yy.yaml")) == format!("{hdr}\n# 要先設定的環境變數：TOKEN\ncommand: uvx\nargs:\n  - yy-server==0.3.0\nenv:\n  TOKEN: ${{TOKEN}}\n");
    own(t, "new mcp --config (claude mcp add, written)", &o, ok);
    let _ = std::fs::remove_file(mcp("yy.yaml"));
    t.w(Path::new(&pl), "[mcp_servers.ww]\nurl = \"https://h.example/mcp\"\nbearer_token_env_var = \"WW_TOKEN\"\n");
    let o = t.kit_out(&["new", "mcp", "--config", &pl, "--to", "team", "--look"]);
    let ok = o.rc == 0 && o.has("\"name\": \"ww\"") && o.has("\"type\": \"http\"") && o.has(r#"headers:\n  Authorization: \"Bearer ${WW_TOKEN}\"\n"#);
    own(t, "new mcp --config (config.toml, --look)", &o, ok);
    t.w(Path::new(&bad), "[[x]]\n");
    let o = t.kit(&["new", "mcp", "--config", &bad, "--to", "team"]);
    own(t, "new mcp --config: a config.toml it cannot read", &o, o.rc == 1 && o.text() == "kit: config.toml 的 [[ ]] kit 看不懂" && !mcp("x.yaml").exists());
    let o = t.kit_out(&["new", "skill", "zz", "--from", "--look"]);
    let ok = o.rc == 1 && o.text() == "{\"error\": {\"code\": \"usage\", \"message\": \"--look 前面那個選項少了它的值\"}}" && !team.join("skills/zz").exists();
    own(t, "new: --look taken as --from's value, not taken", &o, ok);

    // ---------- tools (Windows' recipes, --version read) ----------
    let frob = t.bin().join("frob.cmd");
    t.w(&frob, "@echo frob version 2.5.1\r\n");
    t.w(&team.join("tools/frob.yaml"), "name: frob\ninstall:\n  windows: [winget Frob.Frob, scoop frob]\n  linux: [apt frob]\n");
    t.w(&team.join("tools/nofrob.yaml"), "name: nofrob\ninstall:\n  linux: [apt nofrob]\n");
    let o = t.kit(&["tools"]);
    let way = o.lines().find_map(|l| l.strip_prefix("frob     2.5.1        ")).unwrap_or("");
    let ok = o.rc == 0
        && ["winget install --id Frob.Frob -e --scope user --accept-source-agreements --accept-package-agreements", "scoop install frob", "（這台沒有可以用的安裝方式）"].contains(&way)
        && o.lines().any(|l| l == "nofrob   （沒有）         （這台沒有可以用的安裝方式）")
        && ["git ", "node "].iter().all(|p| o.lines().any(|l| l.starts_with(p)));
    own(t, "tools", &o, ok);
    std::fs::remove_file(&frob).unwrap();

    // ---------- outdated ----------
    let o = t.kit_out(&["outdated", "--json"]);
    own(t, "outdated --json", &o, o.rc == 0 && like(o.text(), &format!("{{\n  {kit},\n  {api},\n  \"at\": §,\n  \"skills\": []\n}}")));
    let o = t.kit(&["outdated", "--diff", "nope"]);
    own(t, "outdated --diff of one never collected", &o, o.rc == 1 && o.text() == "kit: 沒有收過 nope（來源的 third_party.lock 裡沒有它）");
    let o = t.kit_out(&["outdated", "--diff", "nope", "--json"]);
    let ok = o.rc == 1 && o.text() == "{\"error\": {\"code\": \"not_found\", \"message\": \"沒有收過 nope（來源的 third_party.lock 裡沒有它）\"}}";
    own(t, "outdated --diff --json of one never collected", &o, ok);
    let o = t.kit(&["outdated", "--diff", "a\\b"]);
    own(t, "outdated --diff: a \\ in the name, not taken", &o, odd(&o, "outdated-odd"));

    // ---------- channel: words it does not take ----------
    let o = t.kit(&["channel", "show"]);
    own(t, "channel show: no channel, its usage", &o, o.rc == 1 && o.has("用法：kit channel list"));
    let o = t.kit(&["channel", "reply", "--bogus", "x", "y", "z"]);
    own(t, "channel reply: an option it does not take, its usage", &o, o.rc == 1 && o.has("用法：kit channel list"));
}

/// (the runner has no #[test]s of its own)
fn like_works() -> bool {
    like("{\"api\": \"1.69\"}", "{\"api\": \"§.§\"}") && like("abc", "a…c") && like("ac", "a…c") && !like("{\"api\": \"1.x\"}", "{\"api\": \"§.§\"}") && !like("abcd", "a…c") && !like("a", "a§")
}
