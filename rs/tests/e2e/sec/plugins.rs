//! Plugins (tests/sh/plugins.sh, tests/ps/plugins.ps1): kit's own marketplace, each tool installs it, Codex's hooks trusted
//! only for a signed version; kit collect of a whole plugin. Linux and macOS: plugins.sh's steps (fake claude, omp and codex as
//! sh scripts); Windows: plugins.ps1's (the fakes a .cmd starting PowerShell with fake.ps1, as lib.ps1's).
use crate::ctx::{Ctx, Out};
#[path = "../pyjson.rs"]
mod pyjson;
use pyjson::J;
use std::path::Path;

const CODEX_SH: &str = r#"#!/bin/sh
echo "codex $*" >> "$FAKE_LOG"
case "$1 $2" in
  "plugin add") c="$FAKE_DIR/cxcache/${3%@kit}"; rm -rf "$c"; mkdir -p "$c"; cp -R "$HOME/.config/agentkit/plugins/${3%@kit}/." "$c/"
                [ -f "$FAKE_DIR/cxchange" ] && echo changed >> "$c/x"; echo "Installed plugin root: $c";;
  "app-server ") while IFS= read -r l; do
      case $l in
        *'"method":"hooks/list"'*) i=$(printf '%s' "$l" | sed 's/.*"id":\([0-9]*\).*/\1/'); st=untrusted; [ -f "$FAKE_DIR/cxtrusted" ] && st=trusted
            echo "{\"id\":$i,\"result\":{\"data\":[{\"cwd\":\"/\",\"hooks\":[{\"key\":\"demo@kit:hooks/h.json:session_start:0:0\",\"eventName\":\"sessionStart\",\"pluginId\":\"demo@kit\",\"currentHash\":\"sha256:aa/sha256:bb\",\"trustStatus\":\"$st\"},{\"key\":\"/x/hooks.json:stop:0:0\",\"pluginId\":null,\"currentHash\":\"sha256:cc\",\"trustStatus\":\"untrusted\"}]}]}}";;
        *config/batchWrite*) printf '%s\n' "$l" > "$FAKE_DIR/cxwrite"; touch "$FAKE_DIR/cxtrusted"; echo '{"id":3,"result":{"status":"ok"}}';;
        *'"id":1,'*) echo '{"id":1,"result":{}}';;
      esac; done;;
esac
"#;

const FAKE_PS1: &str = r#"$tool = $args[0]; $rest = @($args | Select-Object -Skip 1)
[IO.File]::AppendAllText($env:FAKE_LOG, "$tool $($rest -join ' ')`n")
if ($tool -eq 'codex' -and $rest[0] -eq 'plugin' -and $rest[1] -eq 'add') {
    $n = $rest[2] -replace '@kit$', ''; $c = Join-Path $env:FAKE_DIR "cxcache/$n"
    if (Test-Path -LiteralPath $c) { Remove-Item -LiteralPath $c -Recurse -Force }
    Copy-Item -LiteralPath (Join-Path $env:HOME ".config/agentkit/plugins/$n") -Destination $c -Recurse -Force
    if (Test-Path -LiteralPath (Join-Path $env:FAKE_DIR 'cxchange')) { [IO.File]::AppendAllText((Join-Path $c 'x'), "changed`n") }
    "Installed plugin root: $c"
}
function Own-Hooks { # kit's own hooks in hooks.json, trusted or not as $FAKE_DIR/cxown says (none without it)
    $f = Join-Path $env:FAKE_DIR 'cxown'; if (-not (Test-Path -LiteralPath $f)) { return '' }
    $ts = ([IO.File]::ReadAllText($f)).Trim()
    (@('session_start|sync --hook', 'user_prompt_submit|handoff-hook', 'pre_tool_use|codex-guard', 'stop|task stopcheck --hook', 'post_tool_use|task stopcheck --mid', 'subagent_stop|subagent-hook') | ForEach-Object { $e, $c = $_ -split '\|'
        ',{"key":"/h/.codex/hooks.json:' + $e + ':0:0","source":"user","pluginId":null,"command":"kit ' + $c + '","trustStatus":"' + $ts + '"}' }) -join ''
}
if ($tool -eq 'codex' -and $rest[0] -eq 'app-server') {   # Codex's JSON-RPC on stdin/stdout: hooks/list, config/batchWrite
    while ($null -ne ($l = [Console]::In.ReadLine())) {
        if ($l.Contains('"method":"hooks/list"')) {
            $i = [regex]::Match($l, '"id":([0-9]+)').Groups[1].Value; $st = if (Test-Path -LiteralPath (Join-Path $env:FAKE_DIR 'cxtrusted')) { 'trusted' } else { 'untrusted' }
            [Console]::Out.WriteLine('{"id":' + $i + ',"result":{"data":[{"cwd":"/","hooks":[{"key":"demo@kit:hooks/h.json:session_start:0:0","eventName":"sessionStart","pluginId":"demo@kit","currentHash":"sha256:aa/sha256:bb","trustStatus":"' + $st + '"},{"key":"/x/hooks.json:stop:0:0","pluginId":null,"currentHash":"sha256:cc","trustStatus":"untrusted"}' + $(Own-Hooks) + ']}]}}')
        } elseif ($l.Contains('config/batchWrite')) {
            [IO.File]::WriteAllText((Join-Path $env:FAKE_DIR 'cxwrite'), "$l`n"); [IO.File]::WriteAllText((Join-Path $env:FAKE_DIR 'cxtrusted'), '')
            [Console]::Out.WriteLine('{"id":3,"result":{"status":"ok"}}')
        } elseif ($l.Contains('"id":1,')) { [Console]::Out.WriteLine('{"id":1,"result":{}}') }
        [Console]::Out.Flush()
    }
}
exit 0
"#;

fn wx(t: &Ctx, p: &Path, s: &str) {
    t.w(p, s);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
    }
}
/// the fake tools' log, a line each
fn plog(t: &Ctx, pg: &Path) -> Vec<String> {
    t.read(&pg.join("log")).lines().map(|l| l.trim_end_matches('\r').to_string()).collect()
}
fn has(l: &[String], x: &str) -> bool {
    l.iter().any(|y| y == x)
}
/// find DIR -perm -g+w: anything in it (itself too) others of the group may write
#[cfg(unix)]
fn group_w(d: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Ok(m) = std::fs::symlink_metadata(d) else { return false };
    m.permissions().mode() & 0o020 != 0 || (m.is_dir() && std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| group_w(&e.path())))
}
#[cfg(unix)]
fn chmod_gw(d: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(m) = std::fs::symlink_metadata(d) {
        let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(m.permissions().mode() | 0o020));
        if m.is_dir() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                chmod_gw(&e.path());
            }
        }
    }
}
// (Windows: no group bits; plugins.ps1 has no such steps)
#[cfg(not(unix))]
fn group_w(_: &Path) -> bool {
    false
}
#[cfg(not(unix))]
fn chmod_gw(_: &Path) {}
fn append(t: &Ctx, p: &Path, s: &str) {
    t.w(p, t.read(p) + s);
}
/// a field of third_party.lock's line for NAME (awk -F'\t' '$1 == NAME')
fn lock_line(t: &Ctx, cl: &Path, name: &str) -> Vec<String> {
    t.read(&cl.join("third_party.lock")).lines().map(|l| l.split('\t').map(String::from).collect::<Vec<_>>()).find(|f| f[0] == name).unwrap_or_default()
}
/// the upstream plugin to collect and the library that collects it
fn upstream(t: &Ctx, pu: &Path) {
    t.w(&pu.join(".claude-plugin/plugin.json"), "{\"name\": \"up\", \"description\": \"Up plugin\", \"hooks\": [\"./hooks/a.json\", \"./hooks/band.json\"], \"types\": \"./hooks/band/t.d.ts\"}\n");
    t.w(&pu.join("package.json"), "{\"name\": \"up\", \"pi\": {\"extensions\": [\"./pi-ext/index.js\"]}}\n");
    for (f, s) in [("hooks/a.json", "{\"command\": \"\\\"${CLAUDE_PLUGIN_ROOT}/run.sh\\\"\"}\n"), ("run.sh", "echo top\n"), ("hooks/band.json", "{}\n"), ("hooks/band/t.d.ts", "x\n"), ("hooks/run.js", "run()\n"), ("pi-ext/index.js", "ext()\n"), ("docs/d.md", "doc\n"), (".github/ci.yml", "ci\n"), ("LICENSE", "MIT\n"), (".claude-plugin/marketplace.json", "{\"name\": \"up\"}\n")] {
        t.w(&pu.join(f), s);
    }
    t.w(&pu.join("skills/one/SKILL.md"), "---\nname: one\ndescription: o\n---\nRead ${CLAUDE_PLUGIN_ROOT}/prompts/a.md\n");
    t.w(&pu.join("prompts/a.md"), "a\n");
    t.git(pu, &["init", "-q"]);
    t.git(pu, &["config", "user.name", "t"]);
    t.git(pu, &["config", "user.email", "t@t"]);
    t.git_commit(pu, "up");
}
/// the plugin's parts kept by collect, those it leaves out (tests shared by both)
fn collected(cl: &Path, o: &Out) -> bool {
    let up = cl.join("plugins/up");
    o.rc == 0
        && up.join("hooks/a.json").is_file()
        && up.join("pi-ext/index.js").is_file()
        && up.join("skills/one/SKILL.md").is_file()
        && up.join("LICENSE").is_file()
        && up.join("prompts/a.md").is_file()
        && !up.join("run.sh").exists()
        && !up.join("docs").exists()
        && !up.join(".github").exists()
        && o.has("kit add plugin up")
}
fn look_ok(o: &Out) -> bool {
    let j = J::parse(o.text());
    let s = j.as_ref().and_then(|j| j.get("skills")).map(J::arr).unwrap_or(&[]);
    let sc = |x: &J| match x.get("scripts") {
        Some(J::Arr(v)) => v.iter().any(|y| y.str() == Some("hooks/run.js")),
        Some(J::Str(v)) => v.contains("hooks/run.js"),
        _ => false,
    };
    s.len() == 1 && s[0].get("kind").and_then(J::str) == Some("plugin") && s[0].get("name").and_then(J::str) == Some("up") && s[0].get("description").and_then(J::str) == Some("Up plugin") && sc(&s[0])
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return win(t);
    }
    let tt = t.dir();
    let sa = tt.join("signed");
    std::fs::create_dir_all(&sa).unwrap();
    let key = sa.join("key").display().to_string();
    t.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", "approver", "-f", &key]);
    t.w(&sa.join("allowed_signers"), format!("jay namespaces=\"agentkit\" {}\n", t.read(&sa.join("key.pub")).trim_end()));
    // ---------- plugins: kit's own marketplace, each tool installs it; Codex's hooks trusted only for a signed version ----------
    let (pg, pb) = (tt.join("plug"), tt.join("plug/bin"));
    t.set_home("plug/home");
    let ph = t.home();
    std::fs::create_dir_all(pg.join("src/rules")).unwrap();
    t.env("AGENTKIT_CONFIG", ph.join(".config/agentkit"));
    t.env("AGENTKIT_SOURCES", ph.join("agentkit"));
    t.env("FAKE_LOG", pg.join("log"));
    t.env("FAKE_DIR", &pg);
    let path = std::env::join_paths([pb.clone(), t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap();
    t.env("PATH", path);
    for n in ["claude", "omp"] {
        wx(t, &pb.join(n), &format!("#!/bin/sh\necho \"{n} $*\" >> \"$FAKE_LOG\"\n"));
    }
    wx(t, &pb.join("codex"), CODEX_SH);
    let src = pg.join("src");
    t.w(&src.join("rules/pr.md"), "Plugin rule.\n");
    t.w(&src.join("plugins/demo/.claude-plugin/plugin.json"), "{\"name\": \"demo\", \"version\": \"1.0.0\", \"description\": \"A demo plugin\", \"hooks\": [\"./hooks/h.json\"]}\n");
    t.w(&src.join("plugins/demo/hooks/h.json"), "{\"hooks\": {\"SessionStart\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"node \\\"x.js\\\"\"}]}]}}\n");
    t.w(&src.join("plugins/demo/skills/demo/SKILL.md"), "---\nname: demo\ndescription: d\n---\nbody\n");
    t.git(&src, &["init", "-q"]);
    t.git_commit(&src, "v1");
    let srcs = src.display().to_string();
    t.kit(&["init", &srcs]);
    let o = t.kit(&["list"]);
    t.check("plugins: kit list shows a plugin", o.lines().any(|l| l.trim_start_matches(' ') == "plugin:demo" && l.starts_with(' ')), &[&o]);
    let o = t.kit_out(&["list", "--json"]);
    let j = J::parse(o.text()).unwrap_or(J::Null);
    let plugs: Vec<&J> = j.get("items").map(J::arr).unwrap_or(&[]).iter().filter(|i| i.get("kind").and_then(J::str) == Some("plugin")).collect();
    let sd: Vec<(Option<&str>, Option<&str>)> = plugs.iter().map(|x| (x.get("status").and_then(J::str), x.get("description").and_then(J::str))).collect();
    t.check("plugins: list --json, kind plugin with its description", sd == [(Some("unused"), Some("A demo plugin"))], &[&o]);
    let needs: Vec<&str> = plugs.iter().flat_map(|x| x.get("needs").map(J::arr).unwrap_or(&[])).filter_map(|n| n.get("tool").and_then(J::str)).collect();
    t.check("plugins: list --json, the programs its hooks run (needs)", needs == ["node"], &[&o]);
    let parts: Vec<String> = plugs.iter().map(|x| x.get("parts").map(J::py).unwrap_or_default()).collect();
    t.check("plugins: list --json, what it brings (parts)", parts == ["{\"agents\": [], \"commands\": [], \"hooks\": true, \"mcp\": [], \"skills\": [\"demo\"]}"], &[&o]);
    let cache = ph.join(".claude/plugins/cache/kit/demo");
    std::fs::create_dir_all(cache.join("unknown/hooks")).unwrap();
    chmod_gw(&cache); // (Claude made it on a umask 002 machine)
    let o = t.kit(&["add", "plugin", "demo"]);
    let pc = ph.join(".config/agentkit/plugins");
    let mk = t.read(&pc.join(".claude-plugin/marketplace.json"));
    t.check(
        "plugins: add copies it to kit's marketplace",
        o.rc == 0 && pc.join("demo/hooks/h.json").is_file() && mk.contains("\"name\":\"demo\",\"source\":\"./demo\"") && t.read(&pc.join(".agents/plugins/marketplace.json")).contains("\"path\":\"./demo\""),
        &[&o, &mk],
    );
    let l = plog(t, &pg);
    let pcs = pc.display().to_string();
    t.check(
        "plugins: each tool installs it from kit's marketplace",
        has(&l, &format!("claude plugin marketplace add {pcs} --scope user")) && has(&l, "claude plugin install demo@kit --scope user") && has(&l, "codex plugin add demo@kit") && has(&l, "omp plugin install demo@kit --scope user --force"),
        &[&l.join("\n")],
    );
    let st = t.read(&ph.join(".config/agentkit/state.tsv"));
    let h = st.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f.len() > 2 && f[0] == "plugin" && f[1] == "demo").map(|f| f[2].to_string()).unwrap_or_default();
    t.check(
        "plugins: Claude's entry has kit's content hash as its version; installed again: update re-records it (#152: the cache stayed at unknown)",
        !h.is_empty() && mk.contains(&format!("\"name\":\"demo\",\"source\":\"./demo\",\"version\":\"{h}\"")) && has(&l, "claude plugin update demo@kit --scope user -y"),
        &[&mk, &st, &l.join("\n")],
    );
    t.check("plugins: Claude's own copy of it is no one else's to write (a umask 002 machine: its hooks would not run)", !group_w(&cache), &[]);
    let pend = ph.join(".config/agentkit/notes/pending/codex-hooks-demo");
    t.check(
        "plugins: not signed -> Codex's hooks not trusted by kit, asked instead",
        !pg.join("cxwrite").is_file() && t.read(&pend).contains("/hooks") && o.has("沒有簽章"),
        &[&o],
    );
    chmod_gw(&cache);
    t.kit(&["sync"]); // (a copy made before kit chmod-ed it, nothing new to install)
    t.check("plugins: kit sync makes Claude's copies no one else's to write even with nothing to install (#152: an old cache stayed 775)", !group_w(&cache), &[]);
    let clear = |t: &Ctx| t.w(&pg.join("log"), "");
    clear(t);
    t.kit(&["sync"]);
    let l = plog(t, &pg);
    t.check("plugins: sync with nothing changed installs nothing again", !l.iter().any(|x| x.contains("install") || x.contains("plugin add")), &[&l.join("\n")]);
    // signed later on the computer that signs (no approvals of its own: the approvals and key kit approve remembered)
    let appr = pg.join("appr");
    std::fs::create_dir_all(&appr).unwrap();
    t.git(&appr, &["init", "-q"]);
    t.git(&appr, &["config", "user.name", "t"]);
    t.git(&appr, &["config", "user.email", "t@t"]);
    let apprs = appr.display().to_string();
    t.kit(&["approve", &apprs, &srcs, "--key", &key, "--yes"]);
    clear(t);
    let o = t.kit(&["sync"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: signed after it was installed -> the next sync has Codex trust it (the key that signed here)",
        has(&l, "codex plugin add demo@kit") && !l.iter().any(|x| x.starts_with("claude plugin install") || x.starts_with("omp plugin install")) && pg.join("cxwrite").is_file() && !pend.exists(),
        &[&o, &l.join("\n")],
    );
    clear(t);
    t.kit(&["sync"]);
    let l = plog(t, &pg);
    t.check("plugins: trusted, nothing to do at the next sync", !l.iter().any(|x| x.contains("plugin add") || x.contains("install")), &[&l.join("\n")]);
    let rmcx = || {
        let _ = std::fs::remove_file(pg.join("cxwrite"));
        let _ = std::fs::remove_file(pg.join("cxtrusted"));
    };
    rmcx();
    t.kit(&["rm", "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: rm uninstalls from each tool, kit's copy gone",
        has(&l, "claude plugin uninstall demo@kit --scope user") && has(&l, "codex plugin remove demo@kit") && has(&l, "omp plugin uninstall demo@kit --scope user") && !pc.join("demo").exists() && !pend.exists(),
        &[&l.join("\n")],
    );
    // (#297 H2 ①) the key remembered is a .pub (kit approve --key <.pub> through an agent): still the key that signed here
    let stf = ph.join(".config/agentkit/state.tsv");
    let st0 = t.read(&stf);
    t.w(&stf, st0.lines().map(|l| if l.starts_with("sign\tkey\t") { format!("{l}.pub\n") } else { format!("{l}\n") }).collect::<String>());
    let o = t.kit(&["add", "plugin", "demo"]);
    t.check("plugins: the key kit approve remembered is the .pub (signed through an agent): Codex still trusts it", pg.join("cxwrite").is_file() && !pend.exists(), &[&o, &t.read(&stf)]);
    t.kit(&["rm", "plugin", "demo"]);
    rmcx();
    t.w(&stf, st0.clone());
    // (#825, t2j and t10v on 779a7ae7) a machine with only self_update_approvals: (as home; kit-autosign signs there, not a
    // person): that signed list counts for tools.allow, not for a plugin: Codex's hooks still asked (/hooks), not trusted by kit
    let mf = ph.join(".config/agentkit/machine.yaml");
    let m0 = t.read(&mf);
    t.w(&stf, st0.lines().filter(|l| !l.starts_with("sign\t")).map(|l| format!("{l}\n")).collect::<String>());
    append(t, &mf, &format!("self_update_approvals: {apprs}\nself_update_signers: {}\n", sa.join("allowed_signers").display()));
    clear(t);
    let o = t.kit(&["add", "plugin", "demo"]);
    t.check("plugins: only self_update_approvals: (the commit signed there) -> Codex's hooks not trusted by kit, asked instead", !pg.join("cxwrite").is_file() && pend.is_file(), &[&o]);
    t.kit(&["rm", "plugin", "demo"]);
    rmcx();
    t.w(&mf, m0);
    t.w(&stf, st0);
    // signed: the approvals say this commit -> kit has Codex trust the hooks (Codex's own hashes), and asks Codex again
    append(t, &ph.join(".config/agentkit/machine.yaml"), &format!("approvals: {apprs}\nsigners: {}\n", sa.join("allowed_signers").display()));
    clear(t);
    let o = t.kit(&["add", "plugin", "demo"]);
    let w = t.read(&pg.join("cxwrite"));
    t.check(
        "plugins: signed -> Codex trusts the plugin's hooks (only those), checked with Codex",
        w.contains("\"keyPath\":\"hooks.state\"")
            && w.contains("\"demo@kit:hooks/h.json:session_start:0:0\":{\"trusted_hash\":\"sha256:aa\",\"trusted_content_hash\":\"sha256:bb\"}")
            && !w.contains("/x/hooks.json")
            && o.has("Codex 已信任")
            && !pend.exists(),
        &[&o, &w],
    );
    t.kit(&["rm", "plugin", "demo"]);
    rmcx();
    append(t, &src.join("plugins/demo/hooks/h.json"), "more\n");
    t.git(&src, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v2"]);
    let o = t.kit(&["add", "plugin", "demo"]);
    t.check("plugins: a commit nobody signed -> not trusted", !pg.join("cxwrite").is_file() && pend.is_file(), &[&o]);
    t.kit(&["rm", "plugin", "demo"]);
    t.kit(&["approve", &apprs, &srcs, "--key", &key, "--yes"]);
    t.w(&pg.join("cxchange"), "");
    let o = t.kit(&["add", "plugin", "demo"]);
    t.check("plugins: Codex's copy not the same as kit's -> not trusted", !pg.join("cxwrite").is_file() && pend.is_file(), &[&o]);
    let _ = std::fs::remove_file(pg.join("cxchange"));
    // a folder's plugin: Claude --scope local and omp --scope project, run in the folder; Codex only for the account (said)
    let fd = pg.join("fd");
    std::fs::create_dir_all(&fd).unwrap();
    let fds = fd.display().to_string();
    clear(t);
    let o = t.kit(&["add", "--dir", &fds, "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: --dir -> Claude --scope local, omp --scope project ; kit says Codex is account-only",
        o.rc == 0 && has(&l, "claude plugin install demo@kit --scope local") && has(&l, "omp plugin install demo@kit --scope project --force") && o.has("Codex 只能整個帳號裝"),
        &[&o, &l.join("\n")],
    );
    let o = t.kit_out(&["list", "--json", "--dir", &fds]);
    let got = J::parse(o.text()).and_then(|j| j.get("here").and_then(|h| h.get("folder")).and_then(|f| f.get("plugins")).cloned());
    let want = J::parse("[{\"name\": \"demo\", \"tools\": [\"claude\", \"omp\"], \"note\": \"Codex 只能整個帳號裝\"}]");
    t.check("plugins: list --json --dir, here.folder.plugins", got.is_some() && got == want, &[&o]);
    clear(t);
    t.kit(&["rm", "--dir", &fds, "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: rm --dir uninstalls there only",
        has(&l, "claude plugin uninstall demo@kit --scope local") && has(&l, "omp plugin uninstall demo@kit --scope project") && !l.iter().any(|x| x.contains("scope user")),
        &[&l.join("\n")],
    );
    t.kit(&["uninstall"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: uninstall takes them out and kit's marketplace with them",
        has(&l, "claude plugin marketplace remove kit") && has(&l, "omp plugin marketplace remove kit") && !pc.exists(),
        &[&l.join("\n")],
    );
    // collect: the whole plugin, only what the tools load; --skip remembered in the lock, out of plugin.json too
    let pu = pg.join("upstream");
    upstream(t, &pu);
    let cl = pg.join("lib");
    t.w(&cl.join("kit.yaml"), format!("push: direct\nmaintainers: [t@t]\ncollect_sources: [{}]\n", pu.display()));
    t.git(&cl, &["init", "-q"]);
    t.git(&cl, &["config", "user.name", "t"]);
    t.git(&cl, &["config", "user.email", "t@t"]); // (collect: the maintainers of kit.yaml, by git's user.email)
    t.git_commit(&cl, "l");
    let url = format!("file://{}", pu.display());
    t.cd(&cl);
    let o = t.kit_out(&["collect", &url, "--look", "--skip", "hooks/band.json"]);
    t.check("collect --look: a plugin is one item, kind plugin", look_ok(&o), &[&o]);
    let o = t.kit(&["collect", &url, "--skip", "hooks/band.json", "--skip", "hooks/band"]);
    t.check("collect: a plugin into plugins/<name>, only the parts the tools load", collected(&cl, &o), &[&o]);
    let up = cl.join("plugins/up");
    let backup = std::fs::read_dir(up.join(".claude-plugin")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().contains("kit-backup"));
    t.check("collect: not the author's marketplace.json, no kit-backup left", !up.join(".claude-plugin/marketplace.json").exists() && !backup, &[]);
    let pj = t.read(&up.join(".claude-plugin/plugin.json"));
    t.check(
        "collect --skip: left out, and out of plugin.json (hooks, a key naming it)",
        !up.join("hooks/band.json").exists() && !up.join("hooks/band").exists() && !pj.contains("band") && pj.contains("./hooks/a.json"),
        &[&pj],
    );
    let ll = lock_line(t, &cl, "up");
    t.check("collect --skip: the lock remembers it", ll.get(7).map(String::as_str) == Some("hooks/band.json,hooks/band"), &[&ll.join("\t")]);
    t.git_commit(&cl, "up");
    t.w(&pu.join("hooks/band.json.new"), "{}\n");
    t.git_commit(&pu, "up2");
    let o = t.kit(&["collect", "up"]);
    let pj = t.read(&up.join(".claude-plugin/plugin.json"));
    t.check(
        "collect <name> again: the same --skip",
        o.rc == 0 && !up.join("hooks/band.json").exists() && up.join("hooks/band.json.new").is_file() && !pj.contains("band.json\""),
        &[&o, &pj],
    );
    t.w(&cl.join("skills/up/SKILL.md"), "---\nname: up\ndescription: s\n---\nb\n");
    let o = t.kit(&["collect", "up"]);
    t.check("collect: a plugin and a skill may not share a name", o.rc != 0 && o.has("同名的 skill:up"), &[&o]);
    // (#1274) the skill came from the same address (its line in third_party.lock, no plugin): said so, not "take it out first"
    let _ = std::fs::rename(&up, cl.join("up-aside"));
    let o = t.kit(&["collect", "up"]);
    t.check("collect (#1274): the skill was collected from this address: here already", o.rc != 0 && o.has("up 就是從這個網址收的") && !up.exists(), &[&o]);
    let _ = std::fs::rename(cl.join("up-aside"), &up);
    let _ = std::fs::remove_dir_all(cl.join("skills/up"));
    t.cd(&tt);
}

/// plugins.ps1 on Windows
fn win(t: &mut Ctx) {
    let tt = t.dir();
    let file_url = |p: &Path| {
        let p = p.display().to_string().replace('\\', "/");
        if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") }
    };
    let sa = tt.join("signed");
    std::fs::create_dir_all(&sa).unwrap();
    let (key, badkey) = (sa.join("key").display().to_string(), sa.join("badkey").display().to_string());
    let sshk = |t: &Ctx, a: &[&str]| t.run("ssh-keygen", a).rc;
    let mut ssh_ok = sshk(t, &["-q", "-t", "ed25519", "-N", "", "-C", "approver", "-f", &key]) == 0 && sshk(t, &["-q", "-t", "ed25519", "-N", "", "-C", "mallory", "-f", &badkey]) == 0;
    if ssh_ok {
        let tr = sa.join("try.txt");
        t.w(&tr, "x\n");
        ssh_ok = sshk(t, &["-Y", "sign", "-q", "-f", &key, "-n", "agentkit", &tr.display().to_string()]) == 0 && sa.join("try.txt.sig").exists();
    }
    let sas = sa.join("allowed_signers");
    if ssh_ok {
        t.w(&sas, format!("jay namespaces=\"agentkit\" {}\n", t.read(&sa.join("key.pub")).trim()));
    }
    // approved.txt with TEXT, signed by KEY (what kit approve writes)
    let appr_sign = |t: &Ctx, dir: &Path, text: &str| {
        let f = dir.join("approved.txt");
        t.w(&f, text);
        let _ = std::fs::remove_file(dir.join("approved.txt.sig"));
        sshk(t, &["-Y", "sign", "-q", "-f", &key, "-n", "agentkit", &f.display().to_string()]);
    };
    // ---------- plugins: kit's own marketplace, each tool installs it; Codex's hooks trusted only for a signed version ----------
    let (pg, pb) = (tt.join("plug"), tt.join("plug/bin"));
    let saved_home = t.home();
    t.set_home("plug/home");
    let mut h = t.home();
    t.w(&pb.join("fake.ps1"), FAKE_PS1);
    for tn in ["claude", "codex", "omp"] {
        t.w(&t.bin().join(format!("{tn}.cmd")), format!("@powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\\fake.ps1\" {tn} %*\r\n", pb.display()));
    }
    t.env("FAKE_LOG", pg.join("log"));
    t.env("FAKE_DIR", &pg);
    let src = pg.join("src");
    t.w(&src.join("rules/pr.md"), "Plugin rule.\n");
    t.w(&src.join("plugins/demo/.claude-plugin/plugin.json"), "{\"name\": \"demo\", \"version\": \"1.0.0\", \"description\": \"A demo plugin\", \"hooks\": [\"./hooks/h.json\"]}\n");
    t.w(&src.join("plugins/demo/hooks/h.json"), "{\"hooks\": {\"SessionStart\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"node x.js\"}]}]}}\n");
    t.w(&src.join("plugins/demo/skills/demo/SKILL.md"), "---\nname: demo\ndescription: d\n---\nbody\n");
    t.git(&src, &["init", "-q"]);
    t.git_commit(&src, "v1");
    let srcs = src.display().to_string();
    let pc = h.join(".config/agentkit/plugins");
    let pcj = pc.display().to_string().replace('\\', "/");
    let pd = h.join(".config/agentkit/notes/pending");
    let pend = pd.join("codex-hooks-demo");
    let clear = |t: &Ctx| t.w(&pg.join("log"), "");
    t.kit(&["init", &srcs]);
    let cx_at = plog(t, &pg).iter().filter(|l| l.starts_with("codex app-server")).count(); // kit's own hooks in hooks.json: asked Codex once
    let o = t.kit(&["list"]);
    t.check("plugins: kit list shows a plugin", o.lines().any(|l| l.starts_with(' ') && l.trim_start_matches(' ') == "plugin:demo"), &[&o]);
    let o = t.kit_out(&["list", "--json"]);
    let j = J::parse(o.text()).unwrap_or(J::Null);
    let plugs: Vec<&J> = j.get("items").map(J::arr).unwrap_or(&[]).iter().filter(|i| i.get("kind").and_then(J::str) == Some("plugin")).collect();
    t.check(
        "plugins: list --json, kind plugin with its description and the programs its hooks run",
        plugs.len() == 1
            && plugs[0].get("status").and_then(J::str) == Some("unused")
            && plugs[0].get("description").and_then(J::str) == Some("A demo plugin")
            && plugs[0].get("needs").map(J::arr).unwrap_or(&[]).iter().any(|n| n.get("tool").and_then(J::str) == Some("node")),
        &[&o],
    );
    t.check(
        "plugins: list --json, what it brings (parts), as unix/kit prints it",
        o.has("\"parts\": {\"skills\": [\"demo\"], \"commands\": [], \"agents\": [], \"mcp\": [], \"hooks\": true}"),
        &[&o],
    );
    let o = t.kit(&["add", "plugin", "demo"]);
    let mk = t.read(&pc.join(".claude-plugin/marketplace.json"));
    let mk_ok = mk.strip_prefix("{\"name\":\"kit\",\"owner\":{\"name\":\"kit\"},\"plugins\":[{\"name\":\"demo\",\"source\":\"./demo\",\"version\":\"").and_then(|r| r.strip_suffix("\"}]}\n")).is_some_and(|v| !v.is_empty() && !v.contains('"'));
    let am = t.read(&pc.join(".agents/plugins/marketplace.json"));
    t.check(
        "plugins: add copies it to kit's marketplace (the same files as unix/kit)",
        o.rc == 0
            && pc.join("demo/hooks/h.json").exists()
            && pc.join("demo/.claude-plugin/plugin.json").exists()
            && mk_ok
            && am == "{\"name\":\"kit\",\"interface\":{\"displayName\":\"kit\"},\"plugins\":[{\"name\":\"demo\",\"source\":{\"source\":\"local\",\"path\":\"./demo\"},\"policy\":{\"installation\":\"AVAILABLE\",\"authentication\":\"ON_INSTALL\"},\"category\":\"Productivity\"}]}\n",
        &[&o, &mk, &am],
    );
    let l = plog(t, &pg);
    t.check(
        "plugins: each tool installs it from kit's marketplace",
        l.iter().filter(|x| x.replace('\\', "/") == format!("claude plugin marketplace add {pcj} --scope user")).count() == 1
            && has(&l, "claude plugin install demo@kit --scope user")
            && has(&l, "codex plugin add demo@kit")
            && has(&l, "omp plugin install demo@kit --scope user --force"),
        &[&l.join("\n")],
    );
    t.check(
        "plugins: not signed -> Codex's hooks not trusted by kit, asked instead",
        l.iter().filter(|x| x.starts_with("codex app-server")).count() == cx_at && !pg.join("cxwrite").exists() && t.read(&pend).contains("/hooks") && o.has("沒有簽章"),
        &[&o, &l.join("\n")],
    );
    let pl = t.read(&pend);
    let x: Vec<&str> = pl.split('\n').collect();
    t.check("plugins: the pending item is kept until done (no agent)", x.len() > 1 && x[0].is_empty() && x[1].is_empty(), &[&pl]);
    clear(t);
    t.kit(&["sync"]);
    let l = plog(t, &pg);
    t.check("plugins: sync with nothing changed installs nothing again", !l.iter().any(|x| x.contains("install") || x.contains("plugin add")), &[&l.join("\n")]);
    let appr = pg.join("appr");
    let head = |t: &Ctx| t.git(&src, &["rev-parse", "HEAD"]);
    let rmcx = || {
        let _ = std::fs::remove_file(pg.join("cxwrite"));
        let _ = std::fs::remove_file(pg.join("cxtrusted"));
    };
    if ssh_ok {
        // signed later on the computer that signs (no approvals of its own: the approvals and key kit approve remembered)
        appr_sign(t, &appr, &format!("serial: 1\nsrc {}\n", head(t)));
        append(t, &h.join(".config/agentkit/state.tsv"), &format!("sign\tapprovals\t{}\nsign\tkey\t{key}\n", appr.display()));
        clear(t);
        let o = t.kit(&["sync"]);
        let l = plog(t, &pg);
        t.check(
            "plugins: signed after it was installed -> the next sync has Codex trust it (the key that signed here)",
            has(&l, "codex plugin add demo@kit") && !l.iter().any(|x| x.starts_with("claude plugin install") || x.starts_with("omp plugin install")) && pg.join("cxwrite").exists() && !pend.exists() && o.has("Codex 已信任"),
            &[&o, &l.join("\n")],
        );
        clear(t);
        t.kit(&["sync"]);
        let l = plog(t, &pg);
        t.check("plugins: trusted, nothing to do at the next sync", !l.iter().any(|x| x.contains("plugin add") || x.contains("install")), &[&l.join("\n")]);
        rmcx();
    }
    let fd = pg.join("fd");
    std::fs::create_dir_all(&fd).unwrap();
    let fds = fd.display().to_string();
    clear(t);
    let o = t.kit(&["add", "--dir", &fds, "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: --dir -> Claude --scope local, omp --scope project ; kit says Codex is account-only",
        o.rc == 0 && has(&l, "claude plugin install demo@kit --scope local") && has(&l, "omp plugin install demo@kit --scope project --force") && o.has("Codex 只能整個帳號裝"),
        &[&o, &l.join("\n")],
    );
    let o = t.kit_out(&["list", "--json", "--dir", &fds]);
    t.check("plugins: list --json --dir, here.folder.plugins", o.has("\"plugins\": [{\"name\": \"demo\", \"tools\": [\"claude\", \"omp\"], \"note\": \"Codex 只能整個帳號裝\"}]"), &[&o]);
    clear(t);
    t.kit(&["rm", "--dir", &fds, "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: rm --dir uninstalls there only",
        has(&l, "claude plugin uninstall demo@kit --scope local") && has(&l, "omp plugin uninstall demo@kit --scope project") && !l.iter().any(|x| x.contains("scope user")),
        &[&l.join("\n")],
    );
    t.kit(&["rm", "plugin", "demo"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: rm uninstalls from each tool, kit's copy gone",
        has(&l, "claude plugin uninstall demo@kit --scope user") && has(&l, "codex plugin remove demo@kit") && has(&l, "omp plugin uninstall demo@kit --scope user") && !pc.join("demo").exists() && !pend.exists(),
        &[&l.join("\n")],
    );
    t.w(&src.join("plugins/demo/skills/demo/SKILL.md"), "---\nname: demo\ndescription: d2\n---\nbody\n");
    t.git(&src, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v2"]);
    let o = t.kit(&["add", "plugin", "demo"]);
    t.check("plugins: a changed source is copied and installed again", o.rc == 0 && t.read(&pc.join("demo/skills/demo/SKILL.md")).contains("d2"), &[&o]);
    if ssh_ok {
        // this machine's approvals say this commit -> kit has Codex trust the hooks (Codex's own hashes), and asks Codex again
        t.kit(&["rm", "plugin", "demo"]);
        rmcx();
        appr_sign(t, &appr, &format!("serial: 2\nsrc {}\n", head(t)));
        append(t, &h.join(".config/agentkit/machine.yaml"), &format!("approvals: {}\nsigners: {}\n", appr.display(), sas.display()));
        let o = t.kit(&["add", "plugin", "demo"]);
        let w = t.read(&pg.join("cxwrite"));
        t.check(
            "plugins: signed -> Codex trusts the plugin's hooks (only those), checked with Codex",
            w.contains("\"keyPath\":\"hooks.state\"")
                && w.contains("\"demo@kit:hooks/h.json:session_start:0:0\":{\"trusted_hash\":\"sha256:aa\",\"trusted_content_hash\":\"sha256:bb\"}")
                && !w.contains("/x/hooks.json")
                && o.has("Codex 已信任")
                && !pend.exists(),
            &[&o, &w],
        );
        t.kit(&["rm", "plugin", "demo"]);
        rmcx();
        append(t, &src.join("plugins/demo/hooks/h.json"), "\n");
        t.git(&src, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v3"]);
        let o = t.kit(&["add", "plugin", "demo"]);
        t.check(
            "plugins: a commit nobody signed -> not trusted",
            !pg.join("cxwrite").exists() && pend.exists() && t.read(&h.join(".config/agentkit/machine.yaml")).contains("approvals: "),
            &[&o],
        );
        t.kit(&["rm", "plugin", "demo"]);
        appr_sign(t, &appr, &format!("serial: 3\nsrc {}\n", head(t)));
        t.w(&pg.join("cxchange"), "x\n");
        let o = t.kit(&["add", "plugin", "demo"]);
        t.check("plugins: Codex's copy not the same as kit's -> not trusted", !pg.join("cxwrite").exists() && pend.exists(), &[&o]);
        let _ = std::fs::remove_file(pg.join("cxchange"));
    }
    t.kit(&["uninstall"]);
    let l = plog(t, &pg);
    t.check(
        "plugins: uninstall takes them out and kit's marketplace with them",
        has(&l, "claude plugin marketplace remove kit") && has(&l, "omp plugin marketplace remove kit") && has(&l, "codex plugin marketplace remove kit") && !pc.exists(),
        &[&l.join("\n")],
    );
    // collect: the whole plugin, only what the tools load; --skip remembered in the lock, out of plugin.json too
    let pu = pg.join("upstream");
    upstream(t, &pu);
    let cl = pg.join("lib");
    t.w(&cl.join("kit.yaml"), format!("push: direct\nmaintainers: [t@t]\ncollect_sources: [{}]\n", file_url(&pu)));
    t.git(&cl, &["init", "-q"]);
    t.git(&cl, &["config", "user.name", "t"]);
    t.git(&cl, &["config", "user.email", "t@t"]); // (collect: the maintainers of kit.yaml, by git's user.email)
    t.git_commit(&cl, "l");
    let url = file_url(&pu);
    t.cd(&cl);
    let o = t.kit_out(&["collect", &url, "--look", "--skip", "hooks/band.json"]);
    t.check("collect --look: a plugin is one item, kind plugin", look_ok(&o), &[&o]);
    let o = t.kit(&["collect", &url, "--skip", "hooks/band.json", "--skip", "hooks/band"]);
    t.check("collect: a plugin into plugins/<name>, only the parts the tools load", collected(&cl, &o), &[&o]);
    let up = cl.join("plugins/up");
    let pj = t.read(&up.join(".claude-plugin/plugin.json"));
    t.check(
        "collect --skip: left out, and out of plugin.json (hooks, a key naming it); no backup left in the copy",
        !up.join("hooks/band.json").exists()
            && !up.join("hooks/band").exists()
            && !pj.contains("band")
            && pj.contains("./hooks/a.json")
            && !up.join(".claude-plugin/plugin.json.kit-backup").exists()
            && !up.join(".claude-plugin/marketplace.json").exists(),
        &[&pj],
    );
    let lk = t.read(&cl.join("third_party.lock"));
    let date_ok = |d: &str| d.len() == 10 && d.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    let n = lk.split('\n').map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f[0] == "up" && f.len() == 9 && f[7] == "hooks/band.json,hooks/band" && date_ok(f[8])).count();
    t.check(
        "collect --skip: the lock remembers it",
        n == 1 && lk.starts_with("# third_party.lock - written by kit collect; name url path ref commit license date [skip] [upstream-date]"),
        &[&lk],
    );
    t.git_commit(&cl, "up");
    t.w(&pu.join("hooks/band.json.new"), "{}\n");
    t.git_commit(&pu, "up2");
    let o = t.kit(&["collect", "up"]);
    let pj = t.read(&up.join(".claude-plugin/plugin.json"));
    t.check(
        "collect <name> again: the same --skip",
        o.rc == 0 && !up.join("hooks/band.json").exists() && up.join("hooks/band.json.new").exists() && !pj.contains("band.json\""),
        &[&o, &pj],
    );
    t.w(&cl.join("skills/up/SKILL.md"), "---\nname: up\ndescription: s\n---\nb\n");
    let o = t.kit(&["collect", "up"]);
    t.check("collect: a plugin and a skill may not share a name", o.rc != 0 && o.has("同名的 skill:up"), &[&o]);
    let _ = std::fs::remove_dir_all(cl.join("skills/up"));
    let o = t.kit(&["collect", &url, "--skip", "../x"]);
    t.check("collect --skip: a path outside the plugin refused", o.rc != 0 && o.has("--skip 後面要接"), &[&o]);
    t.cd(&tt);
    // Codex runs a new hook only after you trust it (/hooks): kit asks only while Codex has not
    let mut outs = Vec::new();
    for x in ["untrusted", "trusted"] {
        t.w(&pg.join("cxown"), format!("{x}\n"));
        t.set_home(&format!("plug/cx-{x}"));
        h = t.home();
        std::fs::create_dir_all(h.join(".codex")).unwrap();
        outs.push(t.kit(&["init", &srcs]));
    }
    let pend_cx = |x: &str| pg.join(format!("cx-{x}/.config/agentkit/notes/pending/codex-hooks"));
    t.check("codex hooks new, Codex has not trusted them: asked once (/hooks)", outs[0].has("/hooks") && pend_cx("untrusted").exists(), &[&outs[0]]);
    t.check("codex hooks new, Codex already trusts them: not asked", !outs[1].has("/hooks") && !pend_cx("trusted").exists(), &[&outs[1]]);
    t.w(&pg.join("cxown"), "trusted\n");
    t.set_home("plug/cx-untrusted");
    let o = t.kit(&["sync"]);
    t.check("codex hooks trusted later (/hooks): the reminder goes, not asked again", !o.has("/hooks") && !pend_cx("untrusted").exists(), &[&o]);
    let _ = std::fs::remove_file(pg.join("cxown"));
    let _ = saved_home;
}
