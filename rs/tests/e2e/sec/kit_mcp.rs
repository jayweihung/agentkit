//! Claude's MCP in kit's own plugin (kit-mcp): /reload-plugins brings a change, no restart (tests/sh/kit-mcp.sh; Linux and
//! Mac only, as before)
use crate::ctx::{json, Ctx};
use std::path::Path;

#[cfg(unix)]
fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
}
#[cfg(not(unix))]
fn chmod_x(_: &Path) {}
#[cfg(unix)]
fn mode(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.permissions().mode() & 0o7777).unwrap_or(0)
}
#[cfg(not(unix))]
fn mode(_: &Path) -> u32 {
    0
}
/// POSIX cksum's CRC of B (the length after the bytes, the bits turned over at the end)
fn cksum(b: &[u8]) -> u32 {
    let step = |mut c: u32, x: u8| {
        c ^= u32::from(x) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        c
    };
    let mut c = b.iter().fold(0, |c, &x| step(c, x));
    let mut n = b.len();
    while n > 0 {
        c = step(c, (n & 0xff) as u8);
        n >>= 8;
    }
    !c
}
/// the items named N in kit list --json: each one's installed.claude not null
fn kr_installed(s: &str, n: &str) -> Vec<bool> {
    let Ok(d) = kit_rs::json::Doc::parse(s.as_bytes()) else { return Vec::new() };
    let l: Vec<(String, String)> = String::from_utf8_lossy(&d.leaves()).lines().filter_map(|l| l.rsplit_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let idx: Vec<String> = l.iter().filter(|(k, v)| *v == format!("\"{n}\"") && k.starts_with("items\t") && k.ends_with("\tname") && k.matches('\t').count() == 2).map(|(k, _)| k.split('\t').nth(1).unwrap().to_string()).collect();
    idx.iter().map(|i| l.iter().any(|(k, v)| (*k == format!("items\t{i}\tinstalled\tclaude") || k.starts_with(&format!("items\t{i}\tinstalled\tclaude\t"))) && v != "null")).collect()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    let mg = t.dir().join("mcpplug");
    let mpb = mg.join("bin");
    t.set_home("mcpplug/home");
    let mph = t.home();
    t.env("AGENTKIT_CONFIG", mph.join(".config/agentkit"));
    t.env("AGENTKIT_SOURCES", mph.join("agentkit"));
    let path = std::env::join_paths([mpb.clone(), t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap();
    t.env("PATH", path);
    t.env("FAKE_LOG", mg.join("log"));
    t.env("FAKE_DIR", &mg);
    // a Claude whose version is in $FAKE_DIR/ver; plugin install/uninstall kept in installed_plugins.json ($FAKE_DIR/fail: fails)
    t.w(& &mpb.join("claude"),
        r#"#!/bin/sh
[ "$1" = --version ] && { echo "$(cat "$FAKE_DIR/ver") (Claude Code)"; exit 0; }
echo "claude $*" >> "$FAKE_LOG"
f="$HOME/.claude/plugins/installed_plugins.json"; l="$FAKE_DIR/installed"; touch "$l"
case "$1 $2" in
  "plugin install") [ -f "$FAKE_DIR/fail" ] && { echo "Unknown command" >&2; exit 1; }; echo "$3" >> "$l";;
  "plugin uninstall") grep -vxF "$3" "$l" > "$l.t"; mv "$l.t" "$l";;
esac
mkdir -p "${f%/*}"; printf '{"version":2,"plugins":{%s}}\n' "$(awk '{ printf "%s\"%s\":[{}]", (NR > 1 ? "," : ""), $0 }' "$l")" > "$f"
"#,
    );
    t.w(&mpb.join("omp"), "#!/bin/sh\nexit 0\n");
    chmod_x(&mpb.join("claude"));
    chmod_x(&mpb.join("omp"));
    let src = mg.join("src");
    t.w(&src.join("kit.yaml"), "name: src\nrequired:\n  tools:\n    deny: [mcp__kp__boom]\n");
    for n in ["kp", "kq", "kr"] {
        t.w(&src.join(format!("mcp/{n}.yaml")), format!("name: {n}\ncommand: python3\nargs: [/x/{n}.py]\nenv:\n  TOKEN: ${{KP_TOKEN}}\n"));
    }
    t.git(&src, &["init", "-q"]);
    t.git_commit(&src, "v1");
    let (mcj, mpc, log) = (mph.join(".claude.json"), mph.join(".config/agentkit/plugins"), mg.join("log"));
    t.w(&mcj, "{\"mcpServers\":{\"mine\":{\"command\":\"mine\"},\"kq\":{\"command\":\"my-kq\"}}}\n");
    t.w(&mg.join("ver"), "1.0.0\n");
    let out0 = t.kit(&["init", &src.to_string_lossy()]);
    let out = t.kit(&["add", "mcp", "kp", "kq"]);
    fn j(t: &Ctx, f: &Path, p: &str) -> String {
        json(&t.read(&f), p)
    }
    t.check(
        "mcp plugin: an older Claude -> ~/.claude.json as before, said once",
        j(t, &mcj, "mcpServers.kp.command") == "python3" && !mpc.join("kit-mcp").exists() && out0.has("比 2.1.330 舊") && !out.has("比 2.1.330 舊") && !t.read(&log).contains("plugin install"),
        &[&out0, &out],
    );
    let l = t.kit_out(&["list", "--json"]);
    t.check("mcp plugin: list --json claude_mcp config (an older Claude)", l.json("claude_mcp") == "config", &[&l]);
    t.w(&mg.join("ver"), "2.1.330\n");
    t.w(&mg.join("fail"), "");
    t.kit(&["sync"]);
    let l = t.kit_out(&["list", "--json"]);
    t.check(
        "mcp plugin: the install fails -> still in ~/.claude.json, claude_mcp config",
        j(t, &mcj, "mcpServers.kp.command") == "python3" && !mpc.join("kit-mcp").exists() && l.json("claude_mcp") == "config",
        &[&l],
    );
    let _ = std::fs::remove_file(mg.join("fail"));
    t.w(&log, "");
    let out = t.kit(&["sync"]);
    let l = t.kit_out(&["list", "--json"]);
    t.check("mcp plugin: list --json claude_mcp plugin", l.json("claude_mcp") == "plugin", &[&l, &out]);
    let km = mpc.join("kit-mcp/.mcp.json");
    t.check(
        "mcp plugin: a new Claude -> kit's in kit-mcp, out of ~/.claude.json; yours stay; the env placeholder as it was",
        j(t, &km, "mcpServers.kp.env.TOKEN") == "${KP_TOKEN}"
            && j(t, &mcj, "mcpServers.kp").is_empty()
            && j(t, &mcj, "mcpServers.mine.command") == "mine"
            && j(t, &mcj, "mcpServers.kq.command") == "my-kq"
            && j(t, &km, "mcpServers.kq").is_empty(),
        &[&t.read(&km), &t.read(&mcj)],
    );
    let lg = t.read(&log);
    t.check(
        "mcp plugin: installed once, account scope, listed in kit's marketplace (not Codex's)",
        lg.lines().filter(|l| l.contains("plugin install")).count() == 1
            && lg.lines().any(|l| l == "claude plugin install kit-mcp@kit --scope user")
            && t.read(&mpc.join(".claude-plugin/marketplace.json")).contains("\"name\":\"kit-mcp\"")
            && !t.read(&mpc.join(".agents/plugins/marketplace.json")).contains("kit-mcp")
            && out.has("/reload-plugins"),
        &[&lg, &out],
    );
    let st = t.read(&mph.join(".claude/settings.json"));
    t.check("mcp plugin: the team's MCP deny in both names", st.contains("\"mcp__kp__boom\"") && st.contains("\"mcp__plugin_kit-mcp_kp__boom\""), &[&st]);
    t.check(
        "mcp plugin: not blocked (kit's), the folder private",
        !st.contains("kit-mcp@kit") && mpc.join("kit-mcp").is_dir() && mode(&mpc.join("kit-mcp")) == 0o700,
        &[&st],
    );
    t.w(&log, "");
    t.kit(&["add", "mcp", "kr"]);
    t.check(
        "mcp plugin: kit add -> only its .mcp.json rewritten (no install), the version changes",
        j(t, &km, "mcpServers.kr.command") == "python3" && !t.read(&log).contains("plugin install") && j(t, &mcj, "mcpServers.kr").is_empty(),
        &[&t.read(&log)],
    );
    let l = t.kit_out(&["list", "--json"]);
    t.check("mcp plugin: list --json still has Claude's installed version", kr_installed(l.text(), "kr") == [true], &[&l]);
    t.w(&log, "");
    t.kit(&["rm", "mcp", "kr"]);
    t.check(
        "mcp plugin: kit rm -> out of .mcp.json, still installed",
        j(t, &km, "mcpServers.kr").is_empty() && !j(t, &km, "mcpServers.kp").is_empty() && t.read(&log).is_empty(),
        &[&t.read(&log)],
    );
    let md = mg.join("proj");
    std::fs::create_dir_all(&md).unwrap();
    let mds = md.to_string_lossy().into_owned();
    let mdp = format!("kit-mcp-{:x}", cksum(mds.as_bytes()));
    t.w(&log, "");
    t.kit(&["add", "--dir", &mds, "mcp", "kr"]);
    let (lg, sl) = (t.read(&log), md.join(".claude/settings.local.json"));
    let sls = t.read(&sl);
    // (the folder's key has dots: its path with TAB between)
    let trust = kit_rs::json::Doc::parse(t.read(&mcj).as_bytes()).ok().and_then(|d| d.get(format!("projects\t{mds}\thasTrustDialogAccepted").as_bytes(), b"\t"));
    t.check(
        "mcp plugin --dir: kit-mcp-<id> --scope local; .mcp.json kept for omp, Claude's copy off; folder trusted",
        lg.lines().any(|l| l == format!("claude plugin install {mdp}@kit --scope local"))
            && j(t, &mpc.join(&mdp).join(".mcp.json"), "mcpServers.kr.command") == "python3"
            && j(t, &md.join(".mcp.json"), "mcpServers.kr.command") == "python3"
            && sls.contains("\"kr\"")
            && !json(&sls, "disabledMcpjsonServers").is_empty()
            && json(&sls, "enabledMcpjsonServers").is_empty()
            && trust.as_deref() == Some(b"true\n".as_slice()),
        &[&lg, &sls, &t.read(&mcj)],
    );
    t.check("mcp plugin --dir: the team's deny in the folder plugin's name", sls.contains(&format!("\"mcp__plugin_{mdp}_kp__boom\"")), &[&sls]);
    t.w(&log, "");
    t.kit(&["rm", "--dir", &mds, "mcp", "kr"]);
    let lg = t.read(&log);
    t.check(
        "mcp plugin --dir: kit rm -> uninstalled there, kit's files gone",
        lg.lines().any(|l| l == format!("claude plugin uninstall {mdp}@kit --scope local")) && !mpc.join(&mdp).exists() && !sl.exists() && !md.join(".mcp.json").exists(),
        &[&lg],
    );
    // the plugin install fails (an older claude plugin): the old way, nothing lost
    t.w(&mg.join("fail"), "");
    t.kit(&["add", "--dir", &mds, "mcp", "kr"]);
    let sls = t.read(&sl);
    t.check(
        "mcp plugin --dir: install fails -> enabledMcpjsonServers as before",
        !mpc.join(&mdp).exists() && !json(&sls, "enabledMcpjsonServers").is_empty() && json(&sls, "disabledMcpjsonServers").is_empty(),
        &[&sls],
    );
    t.kit(&["rm", "--dir", &mds, "mcp", "kr"]);
    let _ = std::fs::remove_file(mg.join("fail"));
    t.w(&log, "");
    t.kit(&["uninstall"]);
    let lg = t.read(&log);
    t.check(
        "mcp plugin: kit uninstall -> kit-mcp uninstalled, the marketplace gone, yours stay",
        lg.lines().any(|l| l == "claude plugin uninstall kit-mcp@kit --scope user")
            && lg.lines().any(|l| l == "claude plugin marketplace remove kit")
            && !mpc.exists()
            && j(t, &mcj, "mcpServers.mine.command") == "mine"
            && j(t, &mcj, "mcpServers.kq.command") == "my-kq"
            && j(t, &mcj, "mcpServers.kp").is_empty(),
        &[&lg, &t.read(&mcj)],
    );
}
