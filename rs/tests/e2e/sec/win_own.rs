//! run, open, place, export-self, uninstall, install-tool, install-deps on Windows (tests/ps/win-own.ps1; #291). Programs kit
//! starts are .cmd files here, not the runner's fakes: npm.cmd, claude.cmd are what a Windows machine has, and starting one is
//! part of what is tested. Nothing is installed, the PATH in the registry not touched.
use crate::ctx::{Ctx, Out};
use std::path::Path;

fn has_line(s: &str, l: &str) -> bool {
    s.lines().any(|x| x == l)
}
/// a line KEY<tab>digits
fn num_line(s: &str, key: &str) -> bool {
    s.lines().filter_map(|l| l.strip_prefix(key)?.strip_prefix('\t')).any(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
}
fn arg(o: &Out, a: &str) -> bool {
    o.lines().any(|l| l == a)
}
/// the names in folder D that PRE starts ([] when there is none)
fn names(d: &Path, pre: &str) -> Vec<String> {
    let l = std::fs::read_dir(d).into_iter().flatten().flatten();
    l.map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(pre)).collect()
}

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    let (team, kc, tmp, bin) = (t.team(), t.home().join(".config/agentkit"), t.dir().join("tmp"), t.bin());
    let team_p = t.dir().join("team");
    t.kit(&["init", &team]);
    std::fs::create_dir_all(&tmp).unwrap();
    t.env("TMPDIR", &tmp); // (kit-run.* of its own)

    // ---------- place ----------
    let o = t.kit(&["place"]);
    t.check("own: place: gone since 0.18.0, said, exit 1", o.rc == 1 && o.has("kit place 拿掉了"), &[&o]);

    // ---------- run, open ----------
    let args = t.dir().join("claude-args.txt");
    t.w(&bin.join("claude.cmd"), &format!("@echo %*> \"{}\"\r\n@exit /b 7\r\n", args.display()));
    t.w(&bin.join("codex.cmd"), "@exit /b 0\r\n");
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["run", "gerrit"]);
    // (a dry run keeps its folder to look at, without .kit-pid)
    let kr = o.lines().last().and_then(|l| l.strip_prefix("tmp=")).unwrap_or("").to_string();
    // (#432) Claude's skills (--add-dir) in the folder it opens in (Claude trusts it already); the prompt and mcp.json in TMPDIR's
    let ka = o.lines().skip_while(|l| *l != "--add-dir").nth(1).unwrap_or("").to_string();
    let ours = kr.starts_with(&*tmp.to_string_lossy()) && kr.contains("kit-run.") && Path::new(&ka).parent().and_then(|x| std::fs::canonicalize(x).ok()) == std::fs::canonicalize(t.dir()).ok() && ka.contains(".kit-run.");
    t.check(
        "own: run AGENT (dry run): claude, its prompt file, MCP, tools.only and deny, its own temp folder",
        o.rc == 0 && o.lines().next() == Some("claude") && ["--append-system-prompt-file", "--mcp-config", "Read,Grep,Glob", "--disallowedTools=mcp__gerrit__submit_change"].iter().all(|a| arg(&o, a)) && ours,
        &[&o],
    );
    let kr = Path::new(&kr).to_path_buf();
    let (p, m) = (t.read(&kr.join("prompt.md")), t.read(&kr.join("mcp.json")));
    t.check(
        "own: run (dry run): the skill copied, the rule and the agent in its prompt, the MCP in mcp.json",
        Path::new(&ka).join(".claude/skills/gerrit-review/SKILL.md").exists() && p.contains("Only comment, never submit") && p.contains("You are the Gerrit helper") && m.contains("\"gerrit\":{\"command\":\"uvx\""),
        &[&p, &m],
    );
    let o = t.kit(&["run", "gerrit", "--tool", "codex"]);
    let di: Vec<&str> = o.lines().filter(|l| l.starts_with("developer_instructions=")).collect();
    t.check(
        "own: run --tool codex (dry run): the instructions one argument with no blank, quote or new line (\\uXXXX)",
        o.rc == 0 && arg(&o, "codex") && di.len() == 1 && !di[0].contains(char::is_whitespace) && di[0].contains("\\u000A") && o.lines().filter(|l| l.starts_with("mcp_servers.gerrit=")).count() == 1,
        &[&o],
    );
    let o = t.kit(&["run", "nope"]);
    t.check("own: run an agent no source has: said, exit 1", o.rc == 1 && o.has("找不到 agent nope"), &[&o]);
    let o = t.kit(&["open", "claude", "--tab", "../x"]);
    t.check("own: open --tab with a bad name: said, exit 1, nothing made", o.rc == 1 && !kc.join("x").exists(), &[&o]);
    let o = t.kit(&["open", "claude", "--agent", "gerrit", "--tab", "t5"]);
    let tt = t.read(&kc.join("tabs/t5/tab.tsv"));
    t.check(
        "own: open --agent --tab (dry run): the tab made from its agent, its tool, folder, pid and start",
        o.rc == 0
            && o.lines().last().is_some_and(|l| l.starts_with("tab=") && l.ends_with("t5"))
            && ["agent\tgerrit", "item\tskill\tgerrit-review\tagent", "tool\tclaude"].iter().all(|l| has_line(&tt, l))
            && num_line(&tt, "pid")
            && tt.lines().any(|l| l.starts_with("start\t20"))
            && arg(&o, "--settings"),
        &[&o, &tt],
    );
    t.unenv("KIT_DRY_RUN");
    let o = t.kit(&["run", "gerrit"]);
    let a = t.read(&args);
    let left = names(&tmp, "kit-run.").iter().filter(|n| tmp.join(n).join(".kit-pid").exists()).count() + names(&t.dir(), ".kit-run.").iter().filter(|n| t.dir().join(n).join(".kit-pid").exists()).count();
    t.check(
        "own: run AGENT: the tool waited for, its exit code back; its temp folder and marker gone",
        o.rc == 7 && a.contains("--append-system-prompt-file") && left == 0 && names(&kc.join("run"), "").is_empty(),
        &[&o, &a],
    );
    let _ = std::fs::remove_file(&args);
    let o = t.kit(&["open", "claude", "--tab", "t5", "--", "--resume", "x"]);
    let a = t.read(&args);
    t.check(
        "own: open --tab: the tool waited for (no exec on Windows), its arguments after --, KIT_TAB; the marker gone",
        o.rc == 7 && a.contains("--resume x") && names(&kc.join("run"), "").is_empty(),
        &[&o, &a],
    );
    // (#1034) a terminal that runs kit open itself: the patrol's resume note opens the conversation again in it, once; one with
    // a shell under it, or a note of no conversation id: Claude's exit is its end
    let (note, hcd) = (kc.join("tabs/t5/resume"), t.dir().join("hc-itself"));
    let sid = "0123abcd-0000-4000-8000-000000000000";
    let claude = |t: &Ctx, id: &str| {
        let _ = std::fs::remove_file(&args);
        // (the note as kit writes it, the id alone: an echo here would end it with \r\n)
        t.w(&bin.join("note.txt"), id);
        t.w(&bin.join("claude.cmd"), &format!("@if not exist \"{0}\" type \"%~dp0note.txt\"> \"{1}\"\r\n@echo %* [%KIT_WAITED%]>> \"{0}\"\r\n@exit /b 7\r\n", args.display(), note.display()));
    };
    let hc = |t: &Ctx, a0: &str| t.w(&hcd.join("hc.cmd"), &format!("@echo {{\"state\":\"live\",\"argv\":[\"{a0}\",\"open\"]}}\r\n"));
    t.path_first(&[&hcd, &bin]);
    t.env("HC_TERMINAL_ID", "t5");
    for (a0, id, want) in [("kit", sid, true), ("powershell.exe", sid, false), ("kit", "--continue", false)] {
        hc(t, a0);
        claude(t, id);
        let _ = std::fs::remove_file(&note);
        let o = t.kit_capped(60, &["open", "claude", "--tab", "t5"]);
        let a = t.read(&args);
        let l: Vec<&str> = a.lines().collect();
        let tt = t.read(&kc.join("tabs/t5/tab.tsv"));
        let back = l.len() == 2 && l[1].contains(&format!("--resume {sid}"));
        t.check(
            &format!("own: open in a terminal running {a0}, a resume note of {id}: opened again {want}; KIT_WAITED not Claude's"),
            o.rc == 7 && if want { back } else { l.len() == 1 } && l.iter().all(|x| x.ends_with("[]")) && has_line(&tt, "waits\t1") == (a0 == "kit"),
            &[&o, &a, &tt],
        );
    }
    let _ = std::fs::remove_file(&note);
    t.unenv("HC_TERMINAL_ID");
    // (#1034) what kit leaves running behind (here a patrol's round: an hc of 8 s) does not hold the pipe its caller reads
    t.w(&hcd.join("hc.cmd"), &format!("@if not exist \"{0}\" (echo 1> \"{0}\" & ping -n 9 127.0.0.1 >nul)\r\n@exit /b 1\r\n", hcd.join("slow").display()));
    let (kf, said) = (kc.join("patrol.json"), "{\"stuck\": []}\n");
    t.w(&kf, said);
    let _ = std::fs::File::options().write(true).open(&kf).and_then(|h| h.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(90)));
    t.env("KIT_PATROL_KEEP", "60");
    let t0 = std::time::Instant::now();
    let o = t.kit(&["office", "patrol", "--json"]);
    let took = t0.elapsed().as_secs_f32();
    let done = (0..300).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        t.read(&kf) != said
    });
    t.check("own: a round left running behind: its caller's pipe closed at once", o.text() == said.trim_end() && took < 6.0 && done && hcd.join("slow").exists(), &[&o, &took.to_string(), &done.to_string()]);
    t.env("KIT_PATROL_KEEP", "0");
    t.path_reset();
    // (PATH: the folder of the fake hc only)
    let o = t.kit_path(&[], &["open", "omp"]);
    t.check("own: open a tool not on PATH: said, exit 1", o.rc == 1 && o.has("找不到 omp"), &[&o]);

    // ---------- export-self ----------
    let fr = t.dir().join("fakerepo");
    for (f, s) in [("unix/install.sh", "#!/bin/sh\n"), ("rs/Cargo.toml", "[package]\n"), ("README.md", "hello\n"), ("LICENSE", "MIT\n")] {
        t.w(&fr.join(f), s);
    }
    t.git(&fr, &["init", "-q"]);
    t.git_commit(&fr, "x");
    let exp = |n: &str| t.dir().join(n);
    let (e1, e2, e3) = (exp("exp"), exp("exp2"), exp("exp3"));
    let s = |p: &Path| p.to_string_lossy().replace('\\', "/");
    t.env("KIT_RS_LIB", fr.join("lib")); // (kit's folder: the repo is the first one above it with unix/install.sh and rs/Cargo.toml)
    let o = t.kit(&["export-self", &s(&e1), "--version", "1.2.3"]);
    let v = t.read(&e1.join("VERSION"));
    t.check(
        "own: export-self: the tracked files (no LICENSE), INSTALL.md, VERSION; said",
        o.rc == 0 && o.has("已匯出 5 個檔案") && v == "1.2.3\n" && e1.join("unix/install.sh").exists() && e1.join("INSTALL.md").exists() && !e1.join("LICENSE").exists(),
        &[&o, &v],
    );
    let o = t.kit(&["export-self", &s(&e1)]);
    let v = t.read(&e1.join("VERSION"));
    t.check("own: export-self to a folder with files: said, exit 1, nothing changed", o.rc == 1 && o.has("已經存在而且不是空的") && v == "1.2.3\n", &[&o, &v]);
    let o = t.kit(&["export-self", &s(&e3), "--version", "a b"]);
    t.check("own: export-self --version with a blank: said, exit 1, no folder", o.rc == 1 && o.has("版本只能用") && !e3.exists(), &[&o]);
    t.w(&fr.join("docs/x.md"), concat!("see github", ".com/x\n"));
    t.git_commit(&fr, "y");
    let o = t.kit(&["export-self", &s(&e2)]);
    t.check(
        "own: export-self with a GitHub word: said where, exit 1, the folder taken away",
        o.rc == 1 && o.has("docs/x.md:1: 有 GitHub 的字") && o.has("匯出失敗：1 個問題") && !e2.exists(),
        &[&o],
    );

    // ---------- install-tool ----------
    let tl = t.dir().join("toollib");
    t.env("KIT_RS_LIB", &tl);
    t.w(&tl.join("tools/fakeprog.yaml"), "title: Fake Prog\nbin: [fakeprog]\ninstall:\n  windows: [winget Fake.Prog]\n");
    t.w(&bin.join("winget.cmd"), "@exit /b 1\r\n");
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["install-tool", "fakeprog"]);
    t.check(
        "own: install-tool (dry run): winget for this account",
        o.rc == 0 && o.text() == "kit：執行 winget install --id Fake.Prog -e --scope user --accept-source-agreements --accept-package-agreements",
        &[&o],
    );
    let fp = bin.join("fakeprog.cmd");
    t.w(&fp, "@echo fakeprog version 1.2.3\r\n");
    let o = t.kit(&["install-tool", "fakeprog"]);
    t.check("own: install-tool: the version there read from a .cmd (fakeprog --version)", o.rc == 0 && o.text() == "kit：這台已經有 Fake Prog 1.2.3", &[&o]);
    let o = t.kit(&["install-tool", "fakeprog", "--min", "2"]);
    t.check(
        "own: install-tool --min above it (dry run): winget upgrade",
        o.rc == 0 && o.text() == "kit：執行 winget upgrade --id Fake.Prog -e --accept-source-agreements --accept-package-agreements",
        &[&o],
    );
    t.unenv("KIT_DRY_RUN");
    std::fs::remove_file(&fp).unwrap();
    let o = t.kit(&["install-tool", "fakeprog"]);
    t.check(
        "own: install-tool, winget failing both ways: said, exit 1",
        o.rc == 1 && o.has("改成一般安裝") && o.has("安裝失敗：Fake Prog 的每一種裝法都沒有成功（最後是 winget）"),
        &[&o],
    );
    let o = t.kit(&["install-tool", "nosuch"]);
    t.check("own: install-tool with no recipe: said, exit 1", o.rc == 1 && o.has("kit 不知道怎麼裝 nosuch"), &[&o]);
    t.unenv("KIT_RS_LIB");

    // ---------- install-deps ----------
    // a fake npm: what npm ci would leave (a package with a bin); a fake python whose venv's python.exe is kit-rs.exe (it says 3 to -m pip)
    t.w(
        &bin.join("npm.cmd"),
        "@mkdir node_modules\\left-pad-mcp 2>nul\r\n@echo {\"name\": \"left-pad-mcp\", \"bin\": \"cli.js\"}> node_modules\\left-pad-mcp\\package.json\r\n@echo x> node_modules\\left-pad-mcp\\cli.js\r\n@exit /b 0\r\n",
    );
    let exe = t.kit_rs().display().to_string();
    t.w(
        &bin.join("python.cmd"),
        &format!("@if \"%~1\"==\"-m\" if \"%~2\"==\"venv\" (mkdir \"%~3\\Scripts\" & copy /y \"{exe}\" \"%~3\\Scripts\\python.exe\" >nul & exit /b 0)\r\n@exit /b 1\r\n"),
    );
    for (n, f, s) in [
        ("dep-skill", "package.json", "{\"name\": \"dep-skill\", \"dependencies\": {\"left-pad-mcp\": \"1.0.0\"}}\n"),
        ("dep-bad", "package.json", "{\"name\": \"dep-bad\", \"dependencies\": {\"x\": \"github:a/b\"}}\n"),
        ("dep-py", "requirements.txt", "requests==2.0\n"),
    ] {
        t.w(&team_p.join("skills").join(n).join("SKILL.md"), &format!("---\nname: {n}\ndescription: d\n---\nx\n"));
        t.w(&team_p.join("skills").join(n).join(f), s);
    }
    t.w(&team_p.join("mcp/padmcp.yaml"), "command: npx\nargs: [-y, left-pad-mcp@1.0.0]\n");
    let o = t.kit(&["install-deps", "dep-skill"]);
    let d = kc.join("deps");
    let same = std::fs::read(team_p.join("skills/dep-skill/package.json")).unwrap() == std::fs::read(d.join("dep-skill/.kit-src/package.json")).unwrap_or_default();
    t.check(
        "own: install-deps SKILL: npm run in a folder of its own, swapped in, the files it was made from kept",
        o.rc == 0 && o.has("dep-skill 的 npm 套件裝好了") && d.join("dep-skill/node_modules/left-pad-mcp/cli.js").exists() && same && names(&d, "dep-skill.new.").is_empty() && !kc.join("sync.lock").exists(),
        &[&o],
    );
    let o = t.kit(&["install-deps", "dep-skill"]);
    t.check("own: install-deps again: already there", o.rc == 0 && o.has("dep-skill 的 npm 套件已經裝好了"), &[&o]);
    let o = t.kit(&["install-deps", "dep-bad"]);
    t.check(
        "own: install-deps, a package not from the registry: said, exit 1, nothing installed",
        o.rc == 1 && o.has("kit 不裝這些 npm 套件") && o.has("github:a/b") && !d.join("dep-bad").exists(),
        &[&o],
    );
    let o = t.kit(&["install-deps", "dep-py"]);
    t.check(
        "own: install-deps, pip failing: said, exit 1, the half-made venv taken away",
        o.rc == 1 && o.has("裝套件失敗") && !kc.join("pydeps/dep-py").exists() && !kc.join("pydeps/dep-py.old").exists(),
        &[&o],
    );
    let o = t.kit(&["install-deps", "mcp", "padmcp"]);
    t.check(
        "own: install-deps mcp NAME: its pinned package in mcp-deps, its program found (no awk)",
        o.rc == 0 && o.has("mcp padmcp 的套件裝好了（left-pad-mcp 1.0.0）") && kc.join("mcp-deps/padmcp/node_modules/left-pad-mcp/cli.js").exists(),
        &[&o],
    );
    let o = t.kit(&["install-deps", "nope"]);
    t.check("own: install-deps, no such skill: said, exit 1", o.rc == 1 && o.has("找不到 skill nope"), &[&o]);

    // ---------- uninstall (not --self: that changes this account's PATH in the registry) ----------
    let o = t.kit(&["uninstall"]);
    let c = t.home().join(".claude");
    let md = t.read(&c.join("CLAUDE.md"));
    t.check(
        "own: uninstall: kit's files out, yours kept",
        o.rc == 0
            && o.has("已移除 kit 放進 Claude")
            && ["machine.yaml", "state.tsv", "deps"].iter().all(|f| !kc.join(f).exists())
            && md.contains("Be brief")
            && !md.contains("agentkit")
            && c.join("skills/my-own/SKILL.md").exists()
            && !c.join("skills/gerrit-review").exists(),
        &[&o, &md],
    );
}
