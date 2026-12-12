//! A folder's own (kit add --dir): only agents started there get it (tests/sh/dir.sh, tests/ps/dir.ps1). Linux and macOS:
//! dir.sh's steps; Windows: dir.ps1's (what it ran on Windows).
#[path = "../jdoc.rs"]
mod jdoc;
use crate::ctx::Ctx;
use jdoc::{jget, same_bytes, symlink, J};
use std::path::{Path, PathBuf};

/// set KEY in the JSON object FILE to VAL (JSON text); the rest kept (python's json.dump of it)
fn jset(t: &Ctx, f: &Path, key: &str, val: &str) {
    let Some(J::Obj(mut o)) = J::file(f) else { panic!("{}: not a JSON object", f.display()) };
    let v = J::parse(val).expect("JSON");
    match o.iter_mut().find(|(k, _)| k == key) {
        Some(x) => x.1 = v,
        None => o.push((key.into(), v)),
    }
    t.w(f, J::Obj(o).py(None));
}
/// ls -A DIR | LC_ALL=C sort | tr "\n" " "
fn ls_a(d: &Path) -> String {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v.iter().map(|n| format!("{n} ")).collect()
}
/// python3 with tomllib says FILE is TOML that CHECK (python, d the file) holds for; no python3 with tomllib: true
fn toml_ok(t: &Ctx, f: &Path, check: &str, arg: &str) -> bool {
    if t.run("python3", &["-c", "import tomllib"]).rc != 0 {
        return true;
    }
    let py = format!("import tomllib,sys;d=tomllib.load(open(sys.argv[1],'rb'));a=sys.argv[2];assert {check}");
    t.run("python3", &["-c", &py, &f.to_string_lossy(), arg]).rc == 0
}
fn cp(a: &Path, b: &Path) {
    std::fs::copy(a, b).unwrap_or_else(|e| panic!("cp {} {}: {e}", a.display(), b.display()));
}
fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

pub fn run(t: &mut Ctx) {
    t.team_later();
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

fn unix(t: &mut Ctx) {
    let (d, team) = (t.dir(), PathBuf::from(t.team()));
    t.set_home("home5");
    let h5 = t.home();
    let gh = s(&h5);
    t.w(&h5.join(".codex/config.toml"), "model = \"gpt-5\"\n\n[mcp_servers.mine]\ncommand = \"x\"\n");
    std::fs::create_dir_all(h5.join(".omp/agent")).unwrap();
    cp(&h5.join(".codex/config.toml"), &d.join("codex5.orig"));
    let p = d.join("fproj");
    std::fs::create_dir_all(p.join("sub/deeper")).unwrap();
    let ps = s(&p);
    t.w(&p.join("CLAUDE.md"), "# my notes\n");
    t.w(&p.join(".mcp.json"), "{\n  \"mcpServers\": {\n    \"own\": {\n      \"command\": \"y\"\n    }\n  }\n}\n");
    cp(&p.join("CLAUDE.md"), &d.join("p.claude"));
    cp(&p.join(".mcp.json"), &d.join("p.mcp"));
    t.kit(&["init", &s(&team)]);
    let cx = h5.join(".codex/config.toml");
    cp(&cx, &d.join("codex5.init"));
    let c = t.read(&cx);
    let ok = c.split_once("# agentkit:begin").is_some_and(|(a, b)| {
        let a = a.replace("command = \"x\"\nenabled = false\n", "command = \"x\"\n");
        a.trim_end_matches('\n').to_string() + "\n" == t.read(&d.join("codex5.orig")) && b.contains(&format!("writable_roots = [\"{}\"]", s(&h5.join(".config/agentkit/notes"))))
    });
    t.check("init: Codex config = the user's own (its MCP turned off: not kit's) + kit's block with only the notes folder writable", ok, &[&c]);
    let o = t.kit(&["add", "--dir", &ps, "skill", "gerrit-review"]);
    t.check("add --dir: done, says where", o.rc == 0 && o.has(&ps), &[&o]);
    let ak = t.read(&p.join(".agentkit"));
    t.check("add --dir: .agentkit lists it", ak.lines().any(|l| l == "skill:gerrit-review"), &[&ak]);
    t.check("add --dir: Claude and Codex/omp skill folders", p.join(".claude/skills/gerrit-review/SKILL.md").is_file() && p.join(".agents/skills/gerrit-review/SKILL.md").is_file(), &[]);
    let l = t.kit(&["list"]);
    let listed = l.lines().any(|x| x.strip_prefix('*').is_some_and(|x| x.trim_start_matches(' ').starts_with("skill:gerrit-review")));
    t.check("add --dir: not the account", !h5.join(".claude/skills/gerrit-review").exists() && !h5.join(".agents/skills/gerrit-review").exists() && !listed, &[&l]);
    t.kit(&["add", "--dir", &s(&p.join("sub/deeper")), "rule", "gerrit-flow"]);
    let ak = t.read(&p.join(".agentkit"));
    t.check("add --dir from a sub-folder goes to the folder that has .agentkit", !p.join("sub/deeper/.agentkit").exists() && ak.lines().any(|l| l == "rule:gerrit-flow"), &[&ak]);
    let cm = t.read(&p.join("CLAUDE.md"));
    t.check(
        "add --dir rule: CLAUDE.md keeps the user text, imports the rule",
        cm.lines().next() == Some("# my notes") && cm.lines().any(|l| l.starts_with('@') && l.contains("rules/gerrit-flow.md")),
        &[&cm],
    );
    let ag = t.read(&p.join("AGENTS.md"));
    t.check("add --dir rule: AGENTS.md (Codex, omp) has the text", ag.contains("Only comment, never submit."), &[&ag]);
    let hc = t.read(&h5.join(".claude/CLAUDE.md"));
    t.check("add --dir: account rules untouched", !hc.contains("gerrit-flow"), &[&hc]);
    let c = t.read(&cx);
    t.check(
        "codex: project_root_markers at the top, user part kept, valid TOML",
        c.lines().next().is_some_and(|l| l.contains("agentkit:top:begin"))
            && c.contains("project_root_markers = [\".git\", \".agentkit\"]")
            && c.lines().any(|l| l == "model = \"gpt-5\"")
            && toml_ok(t, &cx, "d['project_root_markers']==['.git','.agentkit'] and d['model']=='gpt-5'", ""),
        &[&c],
    );
    let cj = h5.join(".claude.json");
    if !cj.exists() {
        t.w(&cj, "{\n  \"numStartups\": 1\n}\n");
        chmod600(&cj);
    }
    cp(&cj, &d.join("cj5.before"));
    let o = t.kit(&["add", "--dir", &ps, "mcp", "gerrit"]);
    let pj = jget(&cj, &format!("projects|{ps}"), '|');
    t.check(
        "add --dir mcp: Claude trusts the folder (~/.claude.json projects[DIR]; else Claude asks about the MCP at every start), said",
        pj.as_deref() == Some("{\"hasTrustDialogAccepted\":true}") && o.has(&format!("{ps}：Claude 信任這個資料夾了")),
        &[&o, &pj.unwrap_or_default()],
    );
    t.check("add --dir mcp: ~/.claude.json stays private (600)", mode(&cj) == Some(0o600), &[]);
    let mj = p.join(".mcp.json");
    t.check(
        "add --dir mcp: .mcp.json has it, the user's server kept",
        jget(&mj, "mcpServers.gerrit.command", '.').as_deref() == Some("\"uvx\"") && jget(&mj, "mcpServers.own.command", '.').as_deref() == Some("\"y\""),
        &[&t.read(&mj)],
    );
    let sl = p.join(".claude/settings.local.json");
    let en = jget(&sl, "enabledMcpjsonServers", '.').unwrap_or_default();
    t.check("add --dir mcp: Claude does not ask (settings.local.json)", en.contains("\"gerrit\""), &[&en]);
    let pc = t.read(&p.join(".codex/config.toml"));
    t.check("add --dir mcp: the folder's Codex config", pc.lines().any(|l| l.starts_with("[mcp_servers.gerrit]")), &[&pc]);
    let c = t.read(&cx);
    t.check(
        "add --dir mcp: Codex trusts the folder (valid TOML)",
        c.contains(&format!("[projects.\"{ps}\"]")) && toml_ok(t, &cx, "d['projects'][a]['trust_level']=='trusted'", &ps),
        &[&c],
    );
    t.check("add --dir mcp: not the account", jget(&cj, "mcpServers.gerrit", '.').is_none(), &[&t.read(&cj)]);
    // ${HOME} in an MCP's command and args: this machine's home in every tool's file (omp and Codex do not expand it); other ${VAR} stay
    let gy = team.join("mcp/gerrit.yaml");
    cp(&gy, &d.join("gerrit.yaml.orig"));
    t.w(&gy, "name: gerrit\ncommand: ${HOME}/bin/uv\nargs: [run, --directory, \"${HOME}/src/gerrit-mcp-server\", \"${GERRIT_PROFILE}\", gerrit-mcp-server]\nenv:\n  GERRIT_CONFIG: ${HOME}/.config/gerrit/gerrit_config.json\n");
    t.kit(&["add", "mcp", "gerrit"]);
    t.kit(&["sync"]);
    let want_args = format!("[\"run\",\"--directory\",\"{gh}/src/gerrit-mcp-server\",\"${{GERRIT_PROFILE}}\",\"gerrit-mcp-server\"]");
    let bad: Vec<String> = [cj.clone(), h5.join(".omp/agent/mcp.json"), mj.clone()]
        .iter()
        .filter(|f| {
            let g = J::file(f);
            let g = g.as_ref().and_then(|j| j.at(&["mcpServers", "gerrit"]));
            !g.is_some_and(|g| {
                g.get("command").and_then(J::s) == Some(&format!("{gh}/bin/uv"))
                    && g.get("args").map(J::compact) == Some(want_args.clone())
                    && g.at(&["env", "GERRIT_CONFIG"]).and_then(J::s) == Some("${HOME}/.config/gerrit/gerrit_config.json")
            })
        })
        .map(|f| s(f))
        .collect();
    t.check("${HOME} in command and args: the home in Claude's and omp's files (the account's, the folder's .mcp.json), other ${VAR} and env kept", bad.is_empty(), &[&bad.join(" ")]);
    let ok = [cx.clone(), p.join(".codex/config.toml")].iter().all(|c| {
        let x = t.read(&c);
        x.lines().any(|l| l == format!("command = \"{gh}/bin/uv\"")) && x.lines().any(|l| l == format!("args = [\"run\", \"--directory\", \"{gh}/src/gerrit-mcp-server\", \"${{GERRIT_PROFILE}}\", \"gerrit-mcp-server\"]"))
    });
    t.check("${HOME} in command and args: the home in Codex's (the account's and the folder's config.toml)", ok, &[&t.read(&cx), &t.read(&p.join(".codex/config.toml"))]);
    // turned off in Claude's /mcp (disabledMcpjsonServers wins over enabledMcpjsonServers): kit turns its own MCP on again
    jset(t, &sl, "disabledMcpjsonServers", "[\"mine\",\"gerrit\"]");
    let o = t.kit(&["sync"]);
    let (di, en) = (jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default(), jget(&sl, "enabledMcpjsonServers", '.').unwrap_or_default());
    t.check(
        "a folder's Claude settings turned kit's MCP off: on again, said; the user's other one stays off (and the one not kit's)",
        o.has(&format!("{ps} 的 Claude 設定把 MCP gerrit 關掉了，kit 已經重新打開")) && di == "[\"mine\",\"own\"]" && en == "[\"gerrit\"]",
        &[&o, &di, &en],
    );
    let o = t.kit(&["sync"]);
    t.check("turned on again: not said again", !o.has("重新打開"), &[&o]);
    jset(t, &sl, "disabledMcpjsonServers", "[\"gerrit\"]");
    t.kit(&["sync"]);
    let (di, en) = (jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default(), jget(&sl, "enabledMcpjsonServers", '.').unwrap_or_default());
    t.check("the only one turned off: out of disabledMcpjsonServers (the one not kit's stays)", di == "[\"own\"]" && en == "[\"gerrit\"]", &[&di, &en]);
    cp(&d.join("gerrit.yaml.orig"), &gy);
    t.kit(&["rm", "mcp", "gerrit"]);
    t.kit(&["sync"]);
    let o = t.kit(&["list", "--json", "--dir", &s(&p.join("sub"))]);
    let here = J::parse(o.text());
    let here = here.as_ref().and_then(|j| j.get("here"));
    let f = here.and_then(|h| h.get("folder"));
    let mut items: Vec<&str> = f.and_then(|f| f.get("items")).map(|i| i.arr().iter().filter_map(J::s).collect()).unwrap_or_default();
    items.sort();
    t.check(
        "list --json: folder = the one with .agentkit, its items",
        f.and_then(|f| f.get("dir")).and_then(J::s) == Some(&ps) && f.and_then(|f| f.get("why")).and_then(J::s) == Some("") && items == ["mcp:gerrit", "rule:gerrit-flow", "skill:gerrit-review"],
        &[&o],
    );
    let hi = here.and_then(|h| h.get("items")).map(J::arr).unwrap_or_default();
    let pth = |i: &J| i.get("path").and_then(J::s).unwrap_or("").to_string();
    t.check(
        "list --json: kit's folder things are not listed again as the folder's own",
        here.is_some()
            && !hi.iter().any(|i| i.get("kind").and_then(J::s) == Some("skill") && i.get("name").and_then(J::s) == Some("gerrit-review"))
            && !hi.iter().any(|i| pth(i).ends_with("AGENTS.md"))
            && hi.iter().any(|i| pth(i).ends_with("/CLAUDE.md")),
        &[&o],
    );
    let o = t.kit(&["add", "--dir", &gh, "skill", "gerrit-review"]);
    t.check("add --dir: refuses the home folder", o.rc != 0 && o.has("家目錄") && !h5.join(".agentkit").exists(), &[&o]);
    let o = t.kit(&["add", "--dir", &s(&d), "skill", "gerrit-review"]);
    t.check("add --dir: refuses a folder the home folder is in", o.rc != 0 && !d.join(".agentkit").exists(), &[&o]);
    let o = t.kit(&["rm", "--dir", &ps, "skill", "gerrit-workflow"]);
    t.check("rm --dir: only what the folder added", o.rc != 0 && o.has("沒有加"), &[&o]);
    let o = t.kit(&["rm", "rule", "gerrit-flow"]);
    t.check("rm: the account hasn't it, a folder has: says which folder and --dir", o.rc != 0 && o.has(&ps) && o.has("kit rm --dir"), &[&o]);
    let sk = team.join("skills/gerrit-review/SKILL.md");
    t.w(&sk, t.read(&sk) + "review v2\n");
    t.kit(&["sync"]);
    t.check(
        "sync updates the folder's copy",
        t.read(&p.join(".claude/skills/gerrit-review/SKILL.md")).contains("review v2") && t.read(&p.join(".agents/skills/gerrit-review/SKILL.md")).contains("review v2"),
        &[],
    );
    t.kit(&["rm", "--dir", &ps, "skill", "gerrit-review"]);
    t.kit(&["rm", "--dir", &ps, "rule", "gerrit-flow"]);
    t.kit(&["rm", "--dir", &ps, "mcp", "gerrit"]);
    let (ls, di) = (ls_a(&p), jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default());
    t.check(
        "rm --dir all: the folder as before, but its .mcp.json server (not kit's, not in git) still off",
        same_bytes(p.join("CLAUDE.md"), d.join("p.claude")) && same_bytes(&mj, d.join("p.mcp")) && ls == ".claude .mcp.json CLAUDE.md sub " && di == "[\"own\"]",
        &[&ls, &di],
    );
    t.check("rm --dir all: Codex config byte-identical to after init", same_bytes(&cx, d.join("codex5.init")), &[&t.read(&cx)]);
    let st = t.read(&h5.join(".config/agentkit/state.tsv"));
    t.check("rm --dir all: kit forgets the folder", !h5.join(".config/agentkit/dirs").exists() && !st.contains(&format!("dir:{ps}:")), &[&st]);
    t.check("rm --dir all: ~/.claude.json byte-identical (kit's trust entry gone)", same_bytes(&cj, d.join("cj5.before")), &[&t.read(&cj)]);
    // Claude's own entry for the folder (not trusted): kit trusts it and puts back false when its MCP goes
    let Some(J::Obj(mut o)) = J::file(&cj) else { panic!(".claude.json") };
    let e = J::parse("{\"allowedTools\":[],\"hasTrustDialogAccepted\":false,\"lastCost\":1}").unwrap();
    match o.iter_mut().find(|(k, _)| k == "projects") {
        Some((_, J::Obj(pr))) => pr.push((ps.clone(), e)),
        _ => o.push(("projects".into(), J::Obj(vec![(ps.clone(), e)]))),
    }
    t.w(&cj, J::Obj(o).py(Some(2)) + "\n");
    cp(&cj, &d.join("cj5.claude"));
    t.kit(&["add", "--dir", &ps, "mcp", "gerrit"]);
    let pj = jget(&cj, &format!("projects|{ps}"), '|').unwrap_or_default();
    t.check("Claude's entry for the folder: trusted, the rest kept", pj == "{\"allowedTools\":[],\"hasTrustDialogAccepted\":true,\"lastCost\":1}", &[&pj]);
    let Some(J::Obj(mut o)) = J::file(&cj) else { panic!(".claude.json") };
    if let Some((_, J::Obj(pr))) = o.iter_mut().find(|(k, _)| k == "projects") {
        if let Some((_, J::Obj(e))) = pr.iter_mut().find(|(k, _)| *k == ps) {
            e.iter_mut().filter(|(k, _)| k == "hasTrustDialogAccepted").for_each(|x| x.1 = J::Bool(false));
        }
    }
    t.w(&cj, J::Obj(o).py(Some(2)) + "\n");
    t.kit(&["sync"]);
    let tr = jget(&cj, &format!("projects|{ps}|hasTrustDialogAccepted"), '|').unwrap_or_default();
    t.check("trust turned off while kit's MCP is there: on again", tr == "true", &[&tr]);
    t.kit(&["rm", "--dir", &ps, "mcp", "gerrit"]);
    t.check("rm --dir mcp: Claude's entry as it was (false)", same_bytes(&cj, d.join("cj5.claude")), &[&t.read(&cj)]);
    t.kit(&["add", "--dir", &ps, "skill", "gerrit-review"]);
    t.kit(&["add", "--dir", &ps, "mcp", "gerrit"]);
    let q = d.join("gone");
    std::fs::create_dir_all(&q).unwrap();
    t.kit(&["add", "--dir", &s(&q), "skill", "gerrit-review"]);
    std::fs::remove_dir_all(&q).unwrap();
    t.kit(&["sync"]);
    let dl = t.read(&h5.join(".config/agentkit/dirs"));
    t.check("sync: a folder that is gone leaves the list", !dl.lines().any(|l| l == s(&q)) && dl.lines().any(|l| l == ps), &[&dl]);
    // #291 action 104: a file kit writes in the folder a link out of it (or to nothing): kit add --dir and kit sync refuse, said,
    // nothing written through it; a link inside the folder: written
    let lk = d.join("lnk");
    std::fs::create_dir_all(&lk).unwrap();
    let ls_ = s(&lk);
    t.w(&d.join("outside.md"), "mine\n");
    symlink(d.join("outside.md"), lk.join("CLAUDE.md"));
    let o1 = t.kit(&["add", "--dir", &ls_, "rule", "gerrit-flow"]);
    std::fs::remove_file(lk.join("CLAUDE.md")).unwrap();
    symlink(d.join("nothing.json"), lk.join(".mcp.json"));
    let c2 = t.kit(&["add", "--dir", &ls_, "mcp", "gerrit"]).rc;
    std::fs::remove_file(lk.join(".mcp.json")).unwrap();
    t.w(&lk.join("own.md"), "# own\n");
    symlink("own.md", lk.join("CLAUDE.md"));
    let c3 = t.kit(&["add", "--dir", &ls_, "rule", "gerrit-flow"]).rc;
    let _ = std::fs::remove_file(lk.join("AGENTS.md"));
    symlink(d.join("outside.md"), lk.join("AGENTS.md"));
    cp(&lk.join("own.md"), &d.join("own.keep"));
    cp(&h5.join(".claude/CLAUDE.md"), &d.join("cm.keep"));
    let _ = std::fs::remove_file(h5.join(".claude/CLAUDE.md"));
    let o4 = t.kit(&["sync"]);
    t.check(
        "a folder's file a link out of it, or to nothing: add --dir refuses, said; nothing written there; a link inside: written (#291 action 104)",
        o1.rc == 1 && o1.has(&format!("{ls_}/CLAUDE.md 是連到資料夾外面")) && c2 == 1 && !d.join("nothing.json").exists() && c3 == 0 && t.read(&lk.join("own.md")).contains("gerrit-flow") && t.read(&d.join("outside.md")) == "mine\n",
        &[&o1, &c2, &c3],
    );
    // (bash's kit sync, KIT_RS=off, was the second half of this step: its words now asked of kit-rs's)
    t.check(
        "kit sync, a folder's file a link out of it: said, that folder skipped (its files as they were), the rest done (the account's CLAUDE.md written again), exit 0 (t1h's review S1)",
        o4.rc == 0
            && o4.has(&format!("{ls_}/AGENTS.md 是連到資料夾外面"))
            && o4.has("kit sync 這次跳過這個資料夾")
            && o4.has("AGENTS.md 是連到資料夾外面（或連不到）的連結，kit 不寫資料夾外面的檔：換成一般檔案或拿掉連結再試（kit sync 這次跳過這個資料夾，其他照做）")
            && same_bytes(lk.join("own.md"), d.join("own.keep"))
            && same_bytes(h5.join(".claude/CLAUDE.md"), d.join("cm.keep"))
            && t.read(&d.join("outside.md")) == "mine\n",
        &[&o4],
    );
    // (t1h's review of c5d8a73) the folder kit sync skipped: its ver lines kept as they were (its files not written), not the new
    // version of a rule the account has too; the account's: the new one (two kit syncs: the second was bash's)
    std::fs::remove_file(lk.join("AGENTS.md")).unwrap();
    t.kit(&["add", "--dir", &ls_, "rule", "security"]);
    symlink(d.join("outside.md"), lk.join(".mcp.json"));
    let st5 = h5.join(".config/agentkit/state.tsv");
    let sec = team.join("rules/security.md");
    cp(&sec, &d.join("sec.keep"));
    cp(&lk.join("AGENTS.md"), &d.join("ag.keep"));
    let grab = |pre: &str| t.read(&st5).lines().filter(|l| l.starts_with(pre)).collect::<Vec<_>>().join("\n");
    let (vp, ap) = (format!("dir:{ls_}:ver\t"), "ver\tclaude:rule:security\t");
    let (v0, a0) = (grab(&vp), grab(ap));
    t.w(&sec, t.read(&sec) + "Changed security.\n");
    t.kit(&["sync"]);
    let (v1, a1) = (grab(&vp), grab(ap));
    t.w(&sec, t.read(&sec) + "Changed again.\n");
    t.kit(&["sync"]);
    let (v2, a2) = (grab(&vp), grab(ap));
    t.check(
        "kit sync, a folder skipped (a link out of it): its ver lines as they were, its AGENTS.md too; the account's rule: its new version (kit-rs, bash)",
        !v0.is_empty() && v0.contains("codex:rule:security") && v1 == v0 && v2 == v0 && same_bytes(lk.join("AGENTS.md"), d.join("ag.keep")) && !a0.is_empty() && a1 != a0 && a2 != a1,
        &[&v0, &v1, &v2, &a0, &a1, &a2],
    );
    cp(&d.join("sec.keep"), &sec);
    std::fs::remove_file(lk.join(".mcp.json")).unwrap();
    t.kit(&["rm", "--dir", &ls_, "rule", "security"]);
    let _ = std::fs::remove_file(lk.join("AGENTS.md"));
    t.kit(&["rm", "--dir", &ls_, "rule", "gerrit-flow"]);
    t.kit(&["uninstall"]);
    let ls = ls_a(&p);
    t.check(
        "uninstall: the folder exactly as before",
        same_bytes(p.join("CLAUDE.md"), d.join("p.claude")) && same_bytes(&mj, d.join("p.mcp")) && ls == ".mcp.json CLAUDE.md sub ",
        &[&ls],
    );
    t.check("uninstall: Codex config byte-identical", same_bytes(&cx, d.join("codex5.orig")), &[&t.read(&cx)]);
}

#[cfg(unix)]
fn mode(p: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    let m = std::fs::symlink_metadata(p).ok()?;
    m.is_file().then(|| m.permissions().mode() & 0o7777)
}
#[cfg(not(unix))]
fn mode(_: &Path) -> Option<u32> {
    None
}
#[cfg(unix)]
fn chmod600(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
}
#[cfg(not(unix))]
fn chmod600(_: &Path) {}

fn win(t: &mut Ctx) {
    let (d, team) = (t.dir(), PathBuf::from(t.team()));
    t.set_home("home5");
    let h = t.home();
    let hs = s(&h);
    t.w(&h.join(".codex/config.toml"), "model = \"gpt-5\"\n\n[mcp_servers.mine]\ncommand = \"x\"\n");
    t.w(&h.join(".omp/agent/x"), "");
    cp(&h.join(".codex/config.toml"), &d.join("codex5.orig"));
    let fp = d.join("fproj");
    std::fs::create_dir_all(fp.join("sub").join("deeper")).unwrap();
    t.w(&fp.join("CLAUDE.md"), "# my notes\n");
    t.w(&fp.join(".mcp.json"), "{\n  \"mcpServers\": {\n    \"own\": {\n      \"command\": \"y\"\n    }\n  }\n}\n");
    cp(&fp.join("CLAUDE.md"), &d.join("fp.claude"));
    cp(&fp.join(".mcp.json"), &d.join("fp.mcp"));
    t.kit(&["init", &s(&team)]);
    let cx = h.join(".codex/config.toml");
    cp(&cx, &d.join("codex5.init"));
    let fr = s(&fp);
    let o = t.kit(&["add", "--dir", &fr, "skill", "gerrit-review"]);
    t.check("add --dir: done, says where", o.rc == 0 && o.has(&fr), &[&o]);
    let ak = t.read(&fp.join(".agentkit"));
    t.check(
        "add --dir: .agentkit lists it, Claude and Codex/omp skill folders",
        ak.contains("skill:gerrit-review\n") && fp.join(".claude/skills/gerrit-review/SKILL.md").exists() && fp.join(".agents/skills/gerrit-review/SKILL.md").exists(),
        &[&ak],
    );
    t.check("add --dir: not the account", !h.join(".claude/skills/gerrit-review").exists() && !h.join(".agents/skills/gerrit-review").exists(), &[]);
    t.kit(&["add", "--dir", &s(&fp.join("sub").join("deeper")), "rule", "gerrit-flow"]);
    let ak = t.read(&fp.join(".agentkit"));
    t.check("add --dir from a sub-folder goes to the folder that has .agentkit", !fp.join("sub/deeper/.agentkit").exists() && ak.contains("rule:gerrit-flow"), &[&ak]);
    let c = t.read(&fp.join("CLAUDE.md"));
    t.check(
        "add --dir rule: CLAUDE.md keeps the user text and imports it; AGENTS.md has the text",
        c.starts_with("# my notes\n") && c.contains("rules/gerrit-flow.md") && t.read(&fp.join("AGENTS.md")).contains("Only comment, never submit."),
        &[&c],
    );
    let c = t.read(&cx);
    t.check(
        "codex: project_root_markers at the top, user part kept",
        c.starts_with("# agentkit:top:begin") && c.contains("project_root_markers = [\".git\", \".agentkit\"]") && c.contains("model = \"gpt-5\""),
        &[&c],
    );
    let cj = h.join(".claude.json");
    if !cj.exists() {
        t.w(&cj, "{\n  \"numStartups\": 1\n}\n");
    }
    cp(&cj, &d.join("cj5.before"));
    let ck = fr.replace('\\', "/"); // Claude names a folder with /
    let cproj = || J::file(&cj).and_then(|j| j.at(&["projects", &ck]).cloned());
    let o = t.kit(&["add", "--dir", &fr, "mcp", "gerrit"]);
    let e = cproj();
    t.check(
        "add --dir mcp: Claude trusts the folder (~/.claude.json projects[DIR]; else Claude asks about the MCP at every start), said",
        e.as_ref().map(J::compact).as_deref() == Some("{\"hasTrustDialogAccepted\":true}") && o.has(&format!("{fr}：Claude 信任這個資料夾了")),
        &[&o],
    );
    let (mj, sl) = (fp.join(".mcp.json"), fp.join(".claude/settings.local.json"));
    t.check(
        "add --dir mcp: .mcp.json has it and the own; Claude does not ask",
        jget(&mj, "mcpServers.gerrit.command", '.').as_deref() == Some("\"uvx\"")
            && jget(&mj, "mcpServers.own.command", '.').as_deref() == Some("\"y\"")
            && jget(&sl, "enabledMcpjsonServers", '.').as_deref() == Some("[\"gerrit\"]"),
        &[&t.read(&mj), &t.read(&sl)],
    );
    t.check(
        "add --dir mcp: the folder Codex config, and Codex trusts the folder",
        t.read(&fp.join(".codex/config.toml")).contains("[mcp_servers.gerrit]") && t.read(&cx).contains(&format!("[projects.\"{}\"]\ntrust_level = \"trusted\"", fr.replace('\\', "\\\\"))),
        &[&t.read(&cx)],
    );
    // ${HOME} in an MCP's command and args: this machine's home in every tool's file (omp and Codex do not expand it); other ${VAR} stay
    let gy = team.join("mcp/gerrit.yaml");
    let gyo = t.read(&gy);
    t.w(&gy, "name: gerrit\ncommand: ${HOME}/bin/uv\nargs: [run, --directory, \"${HOME}/src/gerrit-mcp-server\", \"${GERRIT_PROFILE}\", gerrit-mcp-server]\nenv:\n  GERRIT_CONFIG: ${HOME}/.config/gerrit/gerrit_config.json\n");
    t.kit(&["add", "mcp", "gerrit"]);
    t.kit(&["sync"]);
    let hm = [format!("run"), "--directory".into(), format!("{hs}/src/gerrit-mcp-server"), "${GERRIT_PROFILE}".into(), "gerrit-mcp-server".into()];
    let ok = [cj.clone(), h.join(".omp/agent/mcp.json"), mj.clone()].iter().all(|f| {
        let j = J::file(f);
        let g = j.as_ref().and_then(|j| j.at(&["mcpServers", "gerrit"]));
        g.is_some_and(|g| {
            g.get("command").and_then(J::s) == Some(&format!("{hs}/bin/uv"))
                && g.get("args").map(|a| a.arr().iter().filter_map(J::s).map(String::from).collect::<Vec<_>>()) == Some(hm.to_vec())
                && g.at(&["env", "GERRIT_CONFIG"]).and_then(J::s) == Some("${HOME}/.config/gerrit/gerrit_config.json")
        })
    });
    t.check("${HOME} in command and args: the home in Claude's and omp's files (the account's, the folder's .mcp.json), other ${VAR} and env kept", ok, &[&t.read(&cj)]);
    let hq = |x: &str| format!("\"{}\"", x.replace('\\', "\\\\"));
    let ok = [cx.clone(), fp.join(".codex/config.toml")].iter().all(|f| {
        let c = t.read(&f);
        c.contains(&format!("command = {}\n", hq(&format!("{hs}/bin/uv"))))
            && c.contains(&format!("args = [\"run\", \"--directory\", {}, \"${{GERRIT_PROFILE}}\", \"gerrit-mcp-server\"]\n", hq(&format!("{hs}/src/gerrit-mcp-server"))))
    });
    t.check("${HOME} in command and args: the home in Codex's (the account's and the folder's config.toml)", ok, &[&t.read(&cx)]);
    // turned off in Claude's /mcp (disabledMcpjsonServers wins over enabledMcpjsonServers): kit turns its own MCP on again
    t.w(&sl, "{\"enabledMcpjsonServers\": [\"gerrit\"], \"disabledMcpjsonServers\": [\"mine\", \"gerrit\"]}\n");
    let o = t.kit(&["sync"]);
    let (di, en) = (jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default(), jget(&sl, "enabledMcpjsonServers", '.').unwrap_or_default());
    t.check(
        "a folder's Claude settings turned kit's MCP off: on again, said; the user's other one stays off (and the one not kit's)",
        o.has(&format!("{fr} 的 Claude 設定把 MCP gerrit 關掉了，kit 已經重新打開")) && di == "[\"mine\",\"own\"]" && en == "[\"gerrit\"]",
        &[&o, &di, &en],
    );
    let o = t.kit(&["sync"]);
    t.check("turned on again: not said again", !o.has("重新打開"), &[&o]);
    t.w(&sl, "{\"enabledMcpjsonServers\": [\"gerrit\"], \"disabledMcpjsonServers\": [\"gerrit\"]}\n");
    t.kit(&["sync"]);
    let (di, en) = (jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default(), jget(&sl, "enabledMcpjsonServers", '.').unwrap_or_default());
    t.check("the only one turned off: out of disabledMcpjsonServers (the one not kit's stays)", di == "[\"own\"]" && en == "[\"gerrit\"]", &[&di, &en]);
    t.w(&gy, gyo);
    t.kit(&["rm", "mcp", "gerrit"]);
    t.kit(&["sync"]);
    let o = t.kit(&["list", "--json", "--dir", &s(&fp.join("sub"))]);
    t.check(
        "list --json: the folder with .agentkit, its items",
        o.has(&format!("\"folder\": {{\"dir\": \"{}\", \"why\": \"\", \"items\": [\"skill:gerrit-review\", \"rule:gerrit-flow\", \"mcp:gerrit\"], \"agent\": null, \"plugins\": []}}", fr.replace('\\', "\\\\"))),
        &[&o],
    );
    let o = t.kit(&["add", "--dir", &hs, "skill", "gerrit-review"]);
    t.check("add --dir: refuses the home folder", o.rc != 0 && o.has("家目錄") && !h.join(".agentkit").exists(), &[&o]);
    let o = t.kit(&["rm", "--dir", &fr, "skill", "gerrit-workflow"]);
    t.check("rm --dir: only what the folder added", o.rc != 0 && o.has("沒有加"), &[&o]);
    let o = t.kit(&["rm", "rule", "gerrit-flow"]);
    t.check("rm: the account hasn't it, a folder has: says which folder and --dir", o.rc != 0 && o.has(&fr) && o.has("kit rm --dir"), &[&o]);
    t.kit(&["rm", "--dir", &fr, "skill", "gerrit-review"]);
    t.kit(&["rm", "--dir", &fr, "rule", "gerrit-flow"]);
    t.kit(&["rm", "--dir", &fr, "mcp", "gerrit"]);
    let (ls, di) = (ls_a(&fp), jget(&sl, "disabledMcpjsonServers", '.').unwrap_or_default());
    t.check(
        "rm --dir all: the folder as before, but its .mcp.json server (not kit's, not in git) still off",
        same_bytes(d.join("fp.claude"), fp.join("CLAUDE.md")) && same_bytes(d.join("fp.mcp"), &mj) && ls.trim_end() == ".claude .mcp.json CLAUDE.md sub" && di == "[\"own\"]",
        &[&ls, &di],
    );
    t.check(
        "rm --dir all: Codex config byte-identical to after init, kit forgets the folder",
        same_bytes(d.join("codex5.init"), &cx) && !h.join(".config/agentkit/dirs").exists(),
        &[&t.read(&cx)],
    );
    t.check("rm --dir all: ~/.claude.json byte-identical (kit's trust entry gone)", same_bytes(d.join("cj5.before"), &cj), &[&t.read(&cj)]);
    // a name that reaches out of kit's store: refused before kit's copy is taken out (rm "$STORE/rules/NAME".* deleted files elsewhere)
    let kc = h.join(".config/agentkit");
    t.w(&kc.join("v5.txt"), "v\n");
    for nm in ["../../v5", "..\\..\\v5"] {
        let o = t.kit(&["add", "rule", nm]);
        t.check(&format!("add rule '{nm}': refused (bad_name), the file outside kit's store still there"), o.rc != 0 && o.has("名字不能是空的") && kc.join("v5.txt").exists(), &[&o]);
    }
    let o = t.kit(&["add", "mcp", "../../v5"]);
    t.check("add mcp ../../v5: refused, the file still there", o.rc != 0 && kc.join("v5.txt").exists(), &[&o]);
    // .agentkit a link or a folder: kit neither writes through it nor reads it
    t.w(&d.join("victim5"), "v\n");
    let fl = d.join("flink");
    std::fs::create_dir_all(&fl).unwrap();
    let af = fl.join(".agentkit");
    if symlink(d.join("victim5"), &af) {
        let o = t.kit(&["add", "--dir", &s(&fl), "skill", "gerrit-review"]);
        t.check("add --dir: .agentkit a link: refused, the file it points to as it was", o.rc != 0 && o.has("不是一般的檔案") && t.read(&d.join("victim5")) == "v\n", &[&o]);
        let _ = std::fs::remove_file(&af);
    }
    std::fs::create_dir(&af).unwrap();
    let o = t.kit(&["add", "--dir", &s(&fl), "skill", "gerrit-review"]);
    t.check("add --dir: .agentkit a folder: refused", o.rc != 0 && o.has("不是一般的檔案") && !fl.join(".claude").exists(), &[&o]);
    let _ = std::fs::remove_dir_all(&fl);
    // a file kit writes in the folder a link out of it (or to nothing): refused, nothing written there; a link inside: written (#291 action 104)
    let fl = d.join("flink2");
    std::fs::create_dir_all(&fl).unwrap();
    let fls = s(&fl);
    t.w(&d.join("outside5"), "mine\n");
    if symlink(d.join("outside5"), fl.join("CLAUDE.md")) {
        let o = t.kit(&["add", "--dir", &fls, "rule", "gerrit-flow"]);
        t.check("add --dir: CLAUDE.md a link out of the folder: refused, the file it points to as it was", o.rc != 0 && o.has("是連到資料夾外面") && t.read(&d.join("outside5")) == "mine\n", &[&o]);
        let _ = std::fs::remove_file(fl.join("CLAUDE.md"));
        t.w(&fl.join("own.md"), "# own\n");
        symlink(fl.join("own.md"), fl.join("CLAUDE.md"));
        let o = t.kit(&["add", "--dir", &fls, "rule", "gerrit-flow"]);
        t.check("add --dir: CLAUDE.md a link inside the folder: written", o.rc == 0 && t.read(&fl.join("own.md")).contains("gerrit-flow"), &[&o]);
        // t1h's review S2: a link to a link in the folder that points out of it: followed to the end, refused; S1: kit sync says it,
        // leaves that folder as it is, does the rest (exit 0)
        t.kit(&["add", "--dir", &fls, "rule", "security"]);
        let _ = std::fs::remove_file(fl.join("CLAUDE.md"));
        cp(&fl.join("own.md"), &d.join("own5.keep"));
        symlink(d.join("outside5"), fl.join("hop.md"));
        symlink(fl.join("hop.md"), fl.join("CLAUDE.md"));
        let o = t.kit(&["add", "--dir", &fls, "rule", "gerrit-flow"]);
        t.check(
            "add --dir: CLAUDE.md a link to a link out of the folder: refused (followed to the end), the file it points to as it was",
            o.rc != 0 && o.has("是連到資料夾外面") && t.read(&d.join("outside5")) == "mine\n",
            &[&o],
        );
        let o = t.kit(&["sync"]);
        t.check(
            "sync: that folder said and left as it is, the rest done, exit 0 (t1h's review S1)",
            o.rc == 0 && o.has("kit sync 這次跳過這個資料夾") && t.read(&d.join("outside5")) == "mine\n" && same_bytes(d.join("own5.keep"), fl.join("own.md")),
            &[&o],
        );
        // (t1h's review of c5d8a73) that folder's ver lines as they were (its files not written), not the new version of a rule the account has too
        let vl = || t.read(&kc.join("state.tsv")).split('\n').filter(|l| l.starts_with("dir:") && l.contains("flink2:ver\t")).collect::<Vec<_>>().join("\n");
        let v0 = vl();
        let sec = team.join("rules/security.md");
        cp(&sec, &d.join("sec5.keep"));
        t.w(&sec, "Never paste secrets.\nChanged.\n");
        t.kit(&["sync"]);
        let v1 = vl();
        t.check("sync: the skipped folder's ver lines as they were, not its rule's new version", v0.contains("rule:security") && v1 == v0, &[&v0, &v1]);
        cp(&d.join("sec5.keep"), &sec);
        let _ = std::fs::remove_file(fl.join("CLAUDE.md"));
        let _ = std::fs::remove_file(fl.join("hop.md"));
        t.kit(&["rm", "--dir", &fls, "rule", "security"]);
        t.kit(&["rm", "--dir", &fls, "rule", "gerrit-flow"]);
    }
    let _ = std::fs::remove_dir_all(&fl);
    // Claude's own entry for the folder (not trusted): kit trusts it and puts back false when its MCP goes
    let cjt = t.read(&cj);
    let cut = cjt[..cjt.rfind('}').unwrap()].trim_end().to_string();
    t.w(&cj, format!("{cut},\n  \"projects\": {{\n    \"{}\": {{\n      \"allowedTools\": [],\n      \"hasTrustDialogAccepted\": false,\n      \"lastCost\": 1\n    }}\n  }}\n}}\n", ck.replace('\\', "\\\\")));
    cp(&cj, &d.join("cj5.claude"));
    t.kit(&["add", "--dir", &fr, "mcp", "gerrit"]);
    let e = cproj().map(|e| e.compact()).unwrap_or_default();
    t.check("Claude's entry for the folder: trusted, the rest kept", e == "{\"allowedTools\":[],\"hasTrustDialogAccepted\":true,\"lastCost\":1}", &[&e]);
    t.w(&cj, t.read(&cj).replace("\"hasTrustDialogAccepted\": true", "\"hasTrustDialogAccepted\": false"));
    t.kit(&["sync"]);
    let e = cproj().and_then(|e| e.get("hasTrustDialogAccepted").cloned());
    t.check("trust turned off while kit's MCP is there: on again", e == Some(J::Bool(true)), &[&t.read(&cj)]);
    t.kit(&["rm", "--dir", &fr, "mcp", "gerrit"]);
    t.check("rm --dir mcp: Claude's entry as it was (false)", same_bytes(d.join("cj5.claude"), &cj), &[&t.read(&cj)]);
    t.kit(&["add", "--dir", &fr, "skill", "gerrit-review"]);
    t.kit(&["add", "--dir", &fr, "mcp", "gerrit"]);
    t.kit(&["uninstall"]);
    t.check(
        "uninstall: the folder and Codex config exactly as before",
        same_bytes(d.join("fp.claude"), fp.join("CLAUDE.md")) && same_bytes(d.join("fp.mcp"), &mj) && !fp.join(".agentkit").exists() && same_bytes(d.join("codex5.orig"), &cx),
        &[&t.read(&cx)],
    );
}
