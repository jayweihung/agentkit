//! The programs a skill needs (tests/sh/tools.sh, tests/ps/tools.ps1): "needs" and "packages" in kit list --json, kit tools,
//! install-tool, install-deps (npm, pip), what kit run and kit rm do with kit's packages. Linux and macOS: tools.sh's steps
//! (PATH only the fakes and /usr/bin:/bin, as its subshell); Windows: tools.ps1's (npm.cmd, claude.cmd; kit's packages copied,
//! not linked). Ctrl-C: the fake npm or pip sends SIGINT to kit (its parent) and ends as Ctrl-C ends it, in place of the old
//! set -m and kill -INT to a process group (the runner's threads share one).
use crate::ctx::{Ctx, Out};
#[path = "../pyjson.rs"]
mod pyjson;
use pyjson::J;
use std::path::{Path, PathBuf};

// ---------- this section's own ----------

/// PROG's path on the runner's PATH (command -v)
fn which(n: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(n)).find(|p| p.is_file())
}
/// write a script and make it a program (chmod +x; Windows: a .cmd needs none)
fn wx(t: &Ctx, p: &Path, s: &str) {
    t.w(&p, s);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
    }
}
fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}
/// [ -x FILE ]
fn is_x(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    p.is_file()
}
/// ls -d PREFIX* : any name in PREFIX's folder starting with its last part
fn any_like(prefix: &Path) -> bool {
    let (d, n) = (prefix.parent().unwrap_or(Path::new(".")), prefix.file_name().unwrap_or_default().to_string_lossy().into_owned());
    std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with(&n))
}
/// kit ARGS without the check that it did not say 3 (kit run passes the tool's own exit code on: 3 here)
fn kit_any(t: &mut Ctx, args: &[&str]) -> Out {
    if !t.win() {
        return kd(t, args);
    }
    {
        // (kit.cmd's: AGENTKIT_CONFIG when not set)
        t.env("AGENTKIT_CONFIG", format!("{}/.config/agentkit", t.home().display()));
    }
    let o = t.run(&t.kit_rs().to_string_lossy(), args);
    t.unenv("AGENTKIT_CONFIG");
    o
}
/// kit install-deps and kit run as ~/.local/bin/kit runs them (Linux, macOS)
/// a dry run's argument after A (one a line)
fn after(o: &Out, a: &str) -> PathBuf {
    PathBuf::from(o.lines().map(|l| l.trim_end_matches('\r')).skip_while(|l| *l != a).nth(1).unwrap_or(""))
}
fn kd(t: &Ctx, args: &[&str]) -> Out {
    t.run(&t.kit_sh().display().to_string(), args)
}
/// the old nd: an item's needs as python printed them ("" when there is no such item)
fn nd(j: &Option<J>, name: &str) -> String {
    j.as_ref().and_then(|j| j.item("skill", name)).and_then(|i| i.get("needs")).map(J::py).unwrap_or_default()
}
/// the old pk: kit list --json's first package of that kind for that skill (null: none), as python printed it
fn pk(t: &Ctx, name: &str, kind: &str) -> String {
    let j = J::parse(t.kit_out(&["list", "--json"]).text());
    let Some(i) = j.as_ref().and_then(|j| j.item("skill", name)) else { return String::new() };
    let p = i.get("packages").map(J::arr).unwrap_or(&[]).iter().find(|p| p.get("kind").and_then(J::str) == Some(kind));
    p.map(J::py).unwrap_or_else(|| "null".into())
}
/// tools.ps1's PkOf: the first package of that kind for that skill, as kit printed it
fn pk_of(o: &Out, name: &str, kind: &str) -> Option<String> {
    let j = J::parse(o.text())?;
    let i = j.item("skill", name)?;
    i.get("packages")?.arr().iter().find(|p| p.get("kind").and_then(J::str) == Some(kind)).map(J::kit)
}
/// tools.ps1's needs of an item, as kit printed them
fn needs_of(o: &Out, name: &str) -> String {
    J::parse(o.text()).and_then(|j| j.item("skill", name).and_then(|i| i.get("needs")).map(J::kit)).unwrap_or_default()
}
fn has_line_re(o: &Out, f: impl Fn(&str) -> bool) -> bool {
    o.lines().any(f)
}
/// "NAME +REST": the line starts with NAME, one or more blanks, then REST
fn cols(l: &str, name: &str, rest: &str) -> bool {
    l.strip_prefix(name).is_some_and(|x| x.starts_with(' ') && x.trim_start_matches(' ').starts_with(rest))
}

const NPMCI: &str = "npm ci --ignore-scripts --omit=dev --no-audit --no-fund";
const PIPX: &str = "-m pip install --only-binary=:all: --no-input --disable-pip-version-check -r requirements.txt";

pub fn run(t: &mut Ctx) {
    let tt = t.dir();
    // (kit's temporary folders (kit run's, a killed run's) in the section's own, not the machine's)
    let tmp = tt.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    for v in ["TMPDIR", "TMP", "TEMP"] {
        t.env(v, &tmp);
    }
    if t.win() {
        return win(t);
    }
    let (h6, fb, nt) = (tt.join("home6"), tt.join("fakebin"), tt.join("needteam"));
    // left by the sections before: a home that had kit place and kit uninstall
    for d in [".codex", ".omp/agent"] {
        std::fs::create_dir_all(h6.join(d)).unwrap();
    }
    t.w(&h6.join(".claude/settings.json"), "{\"permissions\": {\"deny\": [\"mcp__gerrit__submit_change\"]}}\n");
    // ---------- the programs a skill needs (kit tools / install-tool, "needs" in list --json) ----------
    let ts = tt.display().to_string();
    let fbs = fb.display().to_string();
    wx(t, &fb.join("node"), "#!/bin/sh\necho v16.2.0\n");
    let brew = format!("#!/bin/sh\necho \"$*\" >> \"{ts}/brew.log\"\n[ \"$1\" = upgrade ] && printf \"#!/bin/sh\\necho v26.1.0\\n\" > \"{fbs}/node\" && chmod +x \"{fbs}/node\"\ncase $2 in bad*) exit 1;; frob) printf \"#!/bin/sh\\necho frob 1.2.3\\n\" > \"{fbs}/frob\" && chmod +x \"{fbs}/frob\";; esac\nexit 0\n");
    wx(t, &fb.join("brew"), &brew);
    wx(t, &fb.join("apt-get"), &format!("#!/bin/sh\necho \"$*\" >> \"{ts}/apt.log\"\nexit 1\n")); // (a Linux run as root: never the real one)
    let sk = |n: &str| nt.join("skills").join(n);
    t.w(&sk("drawer").join("SKILL.md"), "---\nname: drawer\ndescription: draws\n---\nRun `node bin/draw.mjs <in>` to draw.\n");
    t.w(&sk("drawer").join("bin/draw.mjs"), "x\n");
    t.w(&sk("drawer").join("package.json"), "{\"name\": \"drawer\", \"engines\": {\"node\": \">=18\"}}\n");
    t.w(&sk("plain").join("SKILL.md"), "---\nname: plain\ndescription: only text\n---\nNo node, no python here.\n");
    t.w(&sk("plain").join("package.json"), "{\"name\": \"plain\", \"private\": true}\n");
    t.w(&sk("plain").join("scripts/check.py"), "print(1)\n");
    t.w(&sk("told").join("SKILL.md"), "---\nname: told\ndescription: says what it needs\nrequires: [node>=20, frob]\n---\nx\n");
    t.w(&nt.join("kit.yaml"), "name: needteam\nrequires:\n  plain: [git]\n");
    std::fs::create_dir_all(nt.join("tools")).unwrap();
    t.w(&sk("packed").join("SKILL.md"), "---\nname: packed\ndescription: has npm packages\n---\nRun `node scripts/run.mjs`.\n");
    t.w(&sk("packed").join("scripts/run.mjs"), "x\n");
    t.w(&sk("packed").join("package.json"), "{\"name\": \"packed\", \"dependencies\": {\"left-pad\": \"1.3.0\"}}\n");
    t.w(&sk("packed").join("package-lock.json"), "{\"lockfileVersion\": 3, \"packages\": {\"\": {\"dependencies\": {\"left-pad\": \"1.3.0\"}}, \"node_modules/left-pad\": {\"version\": \"1.3.0\", \"resolved\": \"https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz\", \"integrity\": \"sha512-XI5MPzVNApjAyhQzphX8BkmKsKUxD4LdyK24iZeQEGg9ylg3cs3KHoxHhvlaXRBmtqI9zaxOttfQ9EE5zORWb4w==\", \"license\": \"WTFPL\"}}}\n");
    t.w(&sk("packed").join(".npmrc"), "registry=http://elsewhere.invalid/\n");
    // npm packages kit must not install: a git dependency; a lock with a package from git; a lock on another registry
    for n in ["npmgit", "npmlock", "npmreg"] {
        t.w(&sk(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
    }
    t.w(&sk("npmgit").join("package.json"), "{\"name\": \"npmgit\", \"dependencies\": {\"left-pad\": \"1.3.0\"}, \"optionalDependencies\": {\"tool\": \"github:someone/tool\"}}\n");
    t.w(&sk("npmlock").join("package.json"), "{\"name\": \"npmlock\", \"dependencies\": {\"tool\": \"^1.0.0\"}}\n");
    t.w(&sk("npmlock").join("package-lock.json"), "{\"lockfileVersion\": 3, \"packages\": {\"\": {}, \"node_modules/tool\": {\"version\": \"1.0.0\", \"resolved\": \"git+ssh://git@git.example.org/someone/tool.git#abc\", \"integrity\": \"sha512-x\"}}}\n");
    t.w(&sk("npmreg").join("package.json"), "{\"name\": \"npmreg\", \"dependencies\": {\"tool\": \"^1.0.0\"}}\n");
    t.w(&sk("npmreg").join("package-lock.json"), "{\"lockfileVersion\": 3, \"packages\": {\"\": {}, \"node_modules/tool\": {\"version\": \"1.0.0\", \"resolved\": \"https://npm.example.com/r/tool/-/tool-1.0.0.tgz\", \"integrity\": \"sha512-x\"}}}\n");
    // a program a skill asks for that kit has no recipe for: never run
    t.w(&sk("asks").join("SKILL.md"), "---\nname: asks\ndescription: x\nrequires: [noprobe]\n---\nx\n");
    wx(t, &fb.join("noprobe"), &format!("#!/bin/sh\necho ran >> \"{ts}/noprobe.log\"\necho noprobe 1.0\n"));
    t.w(&sk("pyskill").join("SKILL.md"), "---\nname: pyskill\ndescription: python packages\n---\nRun `python3 scripts/go.py`.\n");
    t.w(&sk("pyskill").join("scripts/go.py"), "print(1)\n");
    t.w(&sk("pyskill").join("requirements.txt"), "# what it needs\nrequests==2.32.0\nrich[jupyter] >=13, <15 ; python_version >= \"3.9\"\ncertifi ; sys_platform != 'win32' and python_version < \"4\"  # ok\n");
    t.w(&sk("pybad").join("SKILL.md"), "---\nname: pybad\ndescription: b\n---\nx\n");
    t.w(&sk("pybad").join("requirements.txt"), "requests\n--index-url http://elsewhere.invalid/\n");
    // an option after a marker (pip takes it from there too)
    t.w(&sk("pymark").join("SKILL.md"), "---\nname: pymark\ndescription: b\n---\nx\n");
    t.w(&sk("pymark").join("requirements.txt"), "requests ; python_version >= \"3.8\" --config-settings=x=y\n");
    let realpy = which("python3").map(|p| p.display().to_string()).unwrap_or_else(|| "python3".into());
    // (tools.sh's subshell: HOME the home6, PATH the fakes and /usr/bin:/bin)
    t.set_home("home6");
    t.env("PATH", std::env::join_paths([fb.clone(), "/usr/bin".into(), "/bin".into()]).unwrap());
    let ntx = nt.display().to_string();
    t.kit(&["init", &ntx]);
    let j = J::parse(t.kit_out(&["list", "--json"]).text());
    let d = nd(&j, "drawer");
    t.check(
        "needs: SKILL.md runs node, package.json gives the lowest version, too old here, brew is there",
        d == "[{\"have\": \"16.2.0\", \"install\": \"brew upgrade node\", \"min\": \"18\", \"ok\": false, \"title\": \"Node.js\", \"tool\": \"node\"}]",
        &[&d],
    );
    let p = nd(&j, "plain");
    t.check("needs: a package.json or a .py of the author says nothing; kit.yaml requires does", p.contains("\"tool\": \"git\"") && !p.contains("\"tool\": \"node\"") && !p.contains("python"), &[&p]);
    let o = nd(&j, "told");
    t.check("needs: SKILL.md requires, an unknown program has no install", o.contains("\"min\": \"20\"") && o.contains("\"install\": \"\", \"min\": \"\", \"ok\": false, \"title\": \"frob\", \"tool\": \"frob\""), &[&o]);
    let a = nd(&j, "asks");
    t.check("needs: a program kit has no recipe for is not run to look at it", a.contains("\"have\": \"\", \"install\": \"\"") && !tt.join("noprobe.log").exists(), &[&a]);
    let o = t.kit(&["tools"]);
    t.check("tools: what this machine has and how kit would install it", has_line_re(&o, |l| cols(l, "node", "16.2.0") && l.ends_with(" brew install node") && l["node".len()..].trim_start().strip_prefix("16.2.0").is_some_and(|r| r.starts_with(' ') && r.trim_start() == "brew install node")), &[&o]);
    let brewlog = tt.join("brew.log");
    let o = t.kit(&["install-tool", "node"]);
    t.check("install-tool: there (no lowest version asked)", o.has("已經有 Node.js 16.2.0") && !brewlog.exists(), &[&o]);
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["install-tool", "node", "--min", "18"]);
    t.unenv("KIT_DRY_RUN");
    t.check("install-tool --min, dry run: too old -> only says the upgrade command", o.has("執行 brew upgrade node") && !brewlog.exists(), &[&o]);
    let o = t.kit(&["install-tool", "node", "--min", "18"]);
    let bl = t.read(&brewlog);
    t.check("install-tool --min: runs kit's upgrade, then looks again", o.rc == 0 && bl == "upgrade node\n" && o.has("Node.js 26.1.0 裝好了"), &[&o, &bl]);
    let o = t.kit(&["install-tool", "node", "--min", "18"]);
    t.check("install-tool --min: new enough now", o.has("已經有 Node.js 26.1.0"), &[&o]);
    let o = t.kit(&["install-tool", "frob"]);
    t.check("install-tool: no recipe, says how to add one", o.rc != 0 && o.has("tools/frob.yaml"), &[&o]);
    // a source's recipe adds programs, with only "manager package": a manager kit knows, a plain package name; never a command
    let _ = std::fs::remove_file(&brewlog);
    let bad = "[\"sh -c evil\", \"brew frob;rm\", \"curl x\", \"brew user/tap/frob\", \"brew -frob\", \"brew ../frob\", \"brew frob\"]";
    let frob = nt.join("tools/frob.yaml");
    t.w(&frob, format!("name: frob\ntitle: Frob\ninstall:\n  mac: {bad}\n  linux: {bad}\n"));
    let o = t.kit(&["install-tool", "frob"]);
    let bl = t.read(&brewlog);
    t.check("install-tool: a recipe can only pick a known manager and a plain package name", bl == "install frob\n" && o.has("執行 brew install frob") && o.has("Frob 1.2.3 裝好了"), &[&o, &bl]);
    let _ = std::fs::remove_file(&brewlog);
    let _ = std::fs::remove_file(fb.join("frob"));
    t.w(&frob, "name: frob\ntitle: Frob\ninstall:\n  mac: [brew badfrob, brew frob]\n  linux: [brew badfrob, brew frob]\n");
    let o = t.kit(&["install-tool", "frob"]);
    let bl = t.read(&brewlog);
    t.check("install-tool: one way fails -> the next way in the recipe", o.rc == 0 && bl == "install badfrob\ninstall frob\n" && o.has("用 brew 裝失敗") && o.has("Frob 1.2.3 裝好了"), &[&o, &bl]);
    t.w(&frob, "name: frob\ntitle: Frob\ninstall:\n  mac: [brew badfrob]\n  linux: [brew badfrob]\n");
    let _ = std::fs::remove_file(fb.join("frob"));
    let o = t.kit(&["install-tool", "frob"]);
    t.check("install-tool: every way fails -> says so", o.rc != 0 && o.has("每一種裝法都沒有成功（最後是 brew）"), &[&o]);
    t.w(&nt.join("tools/pyfrob.yaml"), "name: pyfrob\ninstall:\n  mac: [pip pyfrob]\n  linux: [pip pyfrob]\n");
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["install-tool", "pyfrob"]);
    t.unenv("KIT_DRY_RUN");
    t.check("install-tool (pip): wheels only, for this account", o.has("執行 python3 -m pip install --user --only-binary=:all: pyfrob"), &[&o]);
    // kit's own recipes (node, python, git) cannot be replaced by a source
    t.w(&nt.join("tools/node.yaml"), "name: node\ntitle: Node\ninstall:\n  mac: [scoop node]\n  linux: [scoop node]\n");
    let _ = std::fs::remove_file(fb.join("node"));
    let _ = std::fs::remove_file(&brewlog);
    let o = t.kit(&["install-tool", "node"]);
    let bl = t.read(&brewlog);
    // (a machine with node in /usr/bin, like a Linux server, has it already: kit tools still shows kit's way)
    let sys_node = Path::new("/usr/bin/node").is_file() || Path::new("/bin/node").is_file();
    t.check("install-tool: kit's own recipe wins over a source's", sys_node || (o.has("執行 brew install node") && bl == "install node\n" && !o.has("scoop")), &[&o, &bl]);
    let o = t.kit(&["tools"]);
    t.check("tools: kit's own recipe for node, not the source's", o.lines().filter(|l| l.starts_with("node ")).any(|l| l.ends_with("brew install node") || l.ends_with("apt-get install -y nodejs")), &[&o]);
    // --version of a program that hangs (and what it started) or never stops talking: a few seconds, 4 KB
    t.w(&nt.join("tools/slowtool.yaml"), "name: slowtool\nbin: [slowtool]\ninstall:\n  mac: [brew slowtool]\n  linux: [brew slowtool]\n");
    wx(t, &fb.join("slowtool"), "#!/bin/sh\nsleep 60\necho slowtool 1.0\n");
    t.w(&nt.join("tools/chatty.yaml"), "name: chatty\nbin: [chatty]\ninstall:\n  mac: [brew chatty]\n  linux: [brew chatty]\n");
    wx(t, &fb.join("chatty"), "#!/bin/sh\nexec yes \"chatty 2.5\"\n");
    t.env("KIT_PROBE_WAIT", "5");
    let o = t.kit_capped(50, &["tools"]);
    t.unenv("KIT_PROBE_WAIT");
    t.check(
        "tools: a --version that hangs is given up, one that never stops is cut",
        o.rc == 0 && o.lines().any(|l| cols(l, "slowtool", "（沒有）")) && o.lines().any(|l| cols(l, "chatty", "2.5 ")),
        &[&o],
    );
    for f in [nt.join("tools/slowtool.yaml"), nt.join("tools/chatty.yaml"), nt.join("tools/pyfrob.yaml"), fb.join("slowtool"), fb.join("chatty")] {
        let _ = std::fs::remove_file(f);
    }
    // a skill's own npm packages (kit install-deps): only when asked, in kit's folder, no package scripts, linked into each copy
    let sys_npm = Path::new("/usr/bin/npm").is_file() || Path::new("/bin/npm").is_file();
    let (pp, pd, pl, plp) = (pk(t, "packed", "npm"), pk(t, "drawer", "npm"), pk(t, "plain", "npm"), pk(t, "plain", "pip"));
    t.check(
        "packages: no npm here, nothing to run it with",
        (sys_npm || pp == "{\"bad\": \"\", \"had\": false, \"install\": \"\", \"kind\": \"npm\", \"ok\": false}") && pd == "null" && pl == "null" && plp == "null",
        &[&pp, &pd, &pl, &plp],
    );
    let npmlog = tt.join("npm.log");
    wx(t, &fb.join("npm"), &format!("#!/bin/sh\necho \"$PWD $*\" >> \"{ts}/npm.log\"\n[ -f .npmrc ] && exit 9\nmkdir -p node_modules/left-pad && echo x > node_modules/left-pad/index.js\n"));
    let pp = pk(t, "packed", "npm");
    t.check("packages: a lock -> npm ci, no package scripts", pp == format!("{{\"bad\": \"\", \"had\": false, \"install\": \"{NPMCI}\", \"kind\": \"npm\", \"ok\": false}}"), &[&pp]);
    t.kit(&["add", "skill", "packed"]);
    t.env("KIT_DRY_RUN", "1");
    let o = kd(t, &["install-deps", "packed"]);
    t.unenv("KIT_DRY_RUN");
    t.check("install-deps, dry run: only says the command", o.has(&format!("執行 {NPMCI}")) && !npmlog.exists(), &[&o]);
    let (s6, c6) = (h6.join(".config/agentkit/deps/packed"), h6.join(".claude/skills/packed"));
    let s6new = PathBuf::from(format!("{}.new.", s6.display()));
    let o = kd(t, &["install-deps", "packed"]);
    let nl = t.read(&npmlog);
    let nl = nl.trim_end_matches('\n').to_string();
    t.check(
        "install-deps: npm ci in a new folder next to kit's, not the source, without the skill's .npmrc",
        o.rc == 0
            && nl.starts_with(&*s6new.to_string_lossy())
            && nl.split_once(' ').map(|x| x.1) == Some("ci --ignore-scripts --omit=dev --no-audit --no-fund")
            && s6.join("node_modules/left-pad/index.js").is_file()
            && !sk("packed").join("node_modules").exists()
            && !s6.join(".npmrc").exists()
            && !any_like(&s6new),
        &[&o, &nl],
    );
    t.check("install-deps: the copy kit put gets node_modules linked to it", is_link(&c6.join("node_modules")) && c6.join("node_modules/left-pad/index.js").is_file(), &[]);
    let pp = pk(t, "packed", "npm");
    t.check("packages: installed now", pp == format!("{{\"bad\": \"\", \"had\": true, \"install\": \"{NPMCI}\", \"kind\": \"npm\", \"ok\": true}}"), &[&pp]);
    let o = kd(t, &["install-deps", "packed"]);
    let nl = t.read(&npmlog);
    t.check("install-deps again: already there, npm not run", o.has("已經裝好了") && nl.lines().count() == 1, &[&o, &nl]);
    let o = t.kit(&["sync"]);
    t.check("sync: the link is not a change to the skill", !o.has("手動") && is_link(&c6.join("node_modules")), &[&o]);
    t.w(&sk("packed").join("package-lock.json"), "{\"lockfileVersion\": 3, \"x\": 1}\n");
    t.kit(&["sync"]);
    let pp = pk(t, "packed", "npm");
    t.check(
        "the skill changed its lock: needs 更新, the new copy has no old packages",
        pp == format!("{{\"bad\": \"\", \"had\": true, \"install\": \"{NPMCI}\", \"kind\": \"npm\", \"ok\": false}}") && c6.join("SKILL.md").is_file() && !c6.join("node_modules").exists(),
        &[&pp],
    );
    let o = kd(t, &["install-deps", "packed"]);
    let nl = t.read(&npmlog);
    t.check("install-deps after the change: again, and linked", o.rc == 0 && nl.lines().count() == 2 && is_link(&c6.join("node_modules")), &[&o, &nl]);
    // kit run: the agent's folder gets the links too, and goes with them (never into kit's store); a dry run has none
    t.w(&nt.join("agents/packer.md"), "---\nname: packer\ndescription: x\nskills: [packed]\n---\nx\n");
    t.env("KIT_DRY_RUN", "1");
    let o = kd(t, &["run", "packer"]);
    t.unenv("KIT_DRY_RUN");
    let (rt, ra) = (PathBuf::from(o.lines().filter_map(|l| l.strip_prefix("tmp=")).last().unwrap_or("")), after(&o, "--add-dir"));
    t.check(
        "run, dry run: the agent's folder to look at, without kit's links",
        ra.join(".claude/skills/packed/SKILL.md").is_file() && !ra.join(".claude/skills/packed/node_modules").exists() && !rt.join(".kit-pid").exists() && !ra.join(".kit-pid").exists(),
        &[&o],
    );
    // (#432) only the skills (--add-dir) in the folder Claude opens in; the prompt and mcp.json (an MCP's tokens) in TMPDIR's
    t.check(
        "run (#432), dry run: the prompt and mcp.json in TMPDIR, not in the folder Claude opens in",
        rt.parent() == Some(tmp.as_path()) && after(&o, "--mcp-config") == rt.join("mcp.json") && after(&o, "--append-system-prompt-file") == rt.join("prompt.md") && rt.join("mcp.json").is_file() && !ra.join("mcp.json").exists(),
        &[&o],
    );
    for d in [&rt, &ra] {
        if !d.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(d);
        }
    }
    let sr = tmp.join(format!("kit-run.kittest{}", std::process::id()));
    std::fs::create_dir_all(sr.join("x")).unwrap();
    t.w(&sr.join(".kit-pid"), "999999\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(s6.join("node_modules"), sr.join("x/node_modules")).unwrap();
    // (#432) a killed run's folder in the folder Claude opened in goes too
    let sh = tt.join(format!(".kit-run.kittest{}", std::process::id()));
    t.w(&sh.join(".kit-pid"), "999999\n");
    wx(t, &fb.join("claude"), &format!("#!/bin/sh\necho \"$*\" > \"{ts}/claude.args\"\n[ -L \"$2/.claude/skills/packed/node_modules\" ] || exit 4\nexit 3\n"));
    let o = kit_any(t, &["run", "packer"]);
    let ca = t.read(&tt.join("claude.args"));
    let rt = ca.lines().find_map(|l| l.strip_prefix("--add-dir ")).and_then(|r| r.split_once(' ')).map(|x| x.0).unwrap_or("").to_string();
    t.check(
        "run: the agent's folder has kit's links; its exit code; the folder gone, kit's packages still there",
        o.rc == 3 && !rt.is_empty() && !Path::new(&rt).exists() && s6.join("node_modules/left-pad/index.js").is_file(),
        &[&o, &ca],
    );
    t.check("run: the folder of a run that was killed goes (its links only)", !sr.exists() && s6.join("node_modules/left-pad/index.js").is_file(), &[]);
    t.check(
        "run (#432): Claude's folder (--add-dir) in the folder it opens in, not TMPDIR (Claude trusts it already: nothing to answer); a killed run's there goes",
        Path::new(&rt).parent().and_then(|x| std::fs::canonicalize(x).ok()) == std::fs::canonicalize(&tt).ok() && rt.contains("/.kit-run.") && !sh.exists(),
        &[&ca],
    );
    let back = t.dir();
    t.cd(t.home());
    t.env("KIT_DRY_RUN", "1");
    let o = kd(t, &["run", "packer"]);
    t.unenv("KIT_DRY_RUN");
    t.cd(back);
    let rh = PathBuf::from(o.lines().filter_map(|l| l.strip_prefix("tmp=")).last().unwrap_or(""));
    t.check("run (#432): from the home folder: Claude's folder in TMPDIR, as before", rh.parent() == Some(tmp.as_path()) && after(&o, "--add-dir") == rh, &[&o]);
    if !rh.as_os_str().is_empty() {
        let _ = std::fs::remove_dir_all(&rh);
    }
    let _ = std::fs::remove_file(fb.join("claude"));
    let _ = std::fs::remove_file(nt.join("agents/packer.md"));
    wx(t, &fb.join("npm"), "#!/bin/sh\nexit 3\n");
    let _ = std::fs::remove_dir_all(&s6);
    let o = kd(t, &["install-deps", "packed"]);
    t.check("install-deps: npm fails -> says so, nothing half-made", o.rc != 0 && o.has("裝套件失敗") && !s6.exists() && !any_like(&s6new), &[&o]);
    // npm stopped halfway (Ctrl-C, the panel closed): its half-made folder goes too (the fake npm: Ctrl-C to kit, then ends as Ctrl-C ends it)
    let lock = h6.join(".config/agentkit/sync.lock");
    wx(t, &fb.join("npm"), &format!("#!/bin/sh\nmkdir -p node_modules/left-pad\necho started > \"{ts}/npm.started\"\nkill -INT $PPID\nexit 130\n"));
    let o = kd(t, &["install-deps", "packed"]);
    t.check(
        "install-deps: stopped halfway (Ctrl-C) -> no half-made folder, no lock left",
        tt.join("npm.started").exists() && !s6.exists() && !any_like(&s6new) && !lock.exists(),
        &[&o],
    );
    let _ = std::fs::remove_file(tt.join("npm.started"));
    // what kit does not install: git, a URL, another registry without your ~/.npmrc
    let pg = pk(t, "npmgit", "npm");
    t.check(
        "packages: a git dependency is shown as refused",
        pg == "{\"bad\": \"package.json: optionalDependencies.tool = github:someone/tool\", \"had\": false, \"install\": \"npm install --ignore-scripts --omit=dev --no-audit --no-fund\", \"kind\": \"npm\", \"ok\": false}",
        &[&pg],
    );
    let (pl, pr) = (pk(t, "npmlock", "npm"), pk(t, "npmreg", "npm"));
    t.check(
        "packages: a lock with a package from git, or from another registry, is refused",
        pl.contains("\"bad\": \"package-lock.json: node_modules/tool: resolved git+ssh://git@git.example.org/someone/tool.git#abc\"") && pr.contains("\"bad\": \"package-lock.json: node_modules/tool: resolved https://npm.example.com/r/tool/-/tool-1.0.0.tgz\""),
        &[&pl, &pr],
    );
    let _ = std::fs::remove_file(&npmlog);
    let o = kd(t, &["install-deps", "npmgit"]);
    t.check(
        "install-deps: refuses a git dependency, npm not run",
        o.rc != 0 && o.has("kit 不裝這些 npm 套件") && o.has("github:someone/tool") && !npmlog.exists() && !h6.join(".config/agentkit/deps/npmgit").exists(),
        &[&o],
    );
    t.w(&h6.join(".npmrc"), "registry = https://npm.example.com/r\n");
    let pr = pk(t, "npmreg", "npm");
    // (grep -o's first "bad": "...")
    let first_bad = pr.find("\"bad\": \"").map(|i| pr[i + 8..].split('"').next().unwrap_or("x").to_string());
    t.check("packages: your own ~/.npmrc registry is fine", first_bad.as_deref() == Some(""), &[&pr]);
    let _ = std::fs::remove_file(h6.join(".npmrc"));
    let o = kd(t, &["install-deps", "drawer"]);
    t.check("install-deps: a skill without packages", o.rc == 0 && o.has("不用另外裝套件"), &[&o]);
    wx(t, &fb.join("npm"), "#!/bin/sh\nmkdir -p node_modules/left-pad && echo x > node_modules/left-pad/index.js\n");
    kd(t, &["install-deps", "packed"]);
    t.kit(&["rm", "skill", "packed"]);
    t.check("rm skill: the copy goes, kit's packages stay (the link only)", !c6.exists() && s6.join("node_modules/left-pad/index.js").is_file(), &[]);
    // Python: a venv of the skill's own, only wheels, requirements.txt with names and versions only
    let venv = |body: &str| format!("#!/bin/sh\n[ \"$1 $2\" = \"-m venv\" ] || exec \"{realpy}\" \"$@\"\nmkdir -p \"$3/bin\" && printf \"{body}\" > \"$3/bin/python\" && chmod +x \"$3/bin/python\"\n");
    wx(t, &fb.join("python3"), &venv(&format!("#!/bin/sh\\necho \\\"\\$PWD \\$*\\\" >> {ts}/pip.log\\n")));
    let (py, pp) = (pk(t, "pyskill", "pip"), pk(t, "packed", "pip"));
    t.check(
        "packages (pip): a requirements.txt -> a venv and pip with wheels only",
        py == format!("{{\"bad\": \"\", \"had\": false, \"install\": \"python3 -m venv venv; venv/bin/python {PIPX}\", \"kind\": \"pip\", \"ok\": false}}") && pp == "null",
        &[&py, &pp],
    );
    let pb = pk(t, "pybad", "pip");
    t.check("packages (pip): a requirements.txt with options is shown as refused", pb.contains("\"bad\": \"2: --index-url http://elsewhere.invalid/\""), &[&pb]);
    let pm = pk(t, "pymark", "pip");
    t.check("packages (pip): an option after a marker is refused too", pm.contains("\"bad\": \"1: requests ; python_version >= \\\"3.8\\\" --config-settings=x=y\""), &[&pm]);
    let piplog = tt.join("pip.log");
    let o = kd(t, &["install-deps", "pybad"]);
    t.check(
        "install-deps (pip): refuses options in requirements.txt, nothing made",
        o.rc != 0 && o.has("第 2: --index-url") && !h6.join(".config/agentkit/pydeps/pybad").exists() && !piplog.exists(),
        &[&o],
    );
    t.kit(&["add", "skill", "pyskill"]);
    let (s7, c7) = (h6.join(".config/agentkit/pydeps/pyskill"), h6.join(".claude/skills/pyskill"));
    let s7old = PathBuf::from(format!("{}.old", s7.display()));
    let o = kd(t, &["install-deps", "pyskill"]);
    let pl = t.read(&piplog);
    t.check(
        "install-deps (pip): a venv in kit's folder, pip with wheels only, run there",
        o.rc == 0 && pl == format!("{} {PIPX}\n", s7.display()) && is_x(&s7.join("venv/bin/python")) && !sk("pyskill").join(".venv").exists() && !s7old.exists(),
        &[&o, &pl],
    );
    let cm = h6.join(".claude/CLAUDE.md");
    t.check(
        "install-deps (pip): the copy gets .venv linked, the instructions say to use it",
        is_link(&c7.join(".venv")) && is_x(&c7.join(".venv/bin/python")) && t.read(&cm).contains(".venv/bin/python"),
        &[&t.read(&cm)],
    );
    // the python line is the account's (for the account's skills), never in a folder's own files
    let pd = tt.join("pyproj");
    t.w(&pd.join("CLAUDE.md"), "# mine\n");
    let pds = pd.display().to_string();
    t.kit(&["add", "--dir", &pds, "skill", "pyskill"]);
    let pdc = t.read(&pd.join("CLAUDE.md"));
    t.check(
        "add --dir with kit's venv: the folder's copy gets .venv, its CLAUDE.md is not touched",
        is_link(&pd.join(".claude/skills/pyskill/.venv")) && pdc == "# mine\n" && !pd.join("AGENTS.md").exists(),
        &[&pdc],
    );
    t.kit(&["rm", "--dir", &pds, "skill", "pyskill"]);
    let mut names: Vec<String> = std::fs::read_dir(&pd).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    let pdc = t.read(&pd.join("CLAUDE.md"));
    t.check("rm --dir with kit's venv: the folder exactly as before", pdc == "# mine\n" && names == ["CLAUDE.md"], &[&pdc, &names.join(" ")]);
    t.kit(&["rm", "skill", "pyskill"]);
    t.check("python line: gone with the skill (kit's venv stays)", is_x(&s7.join("venv/bin/python")) && !t.read(&cm).contains(".venv/bin/python"), &[&t.read(&cm)]);
    t.kit(&["add", "skill", "pyskill"]);
    // (tools.sh's kit.ps1 half of this step ran only with pwsh: kit-rs's own half kept)
    let py = pk(t, "pyskill", "pip");
    t.check("packages (pip): installed now; kit.ps1 sees the same", py.contains("\"ok\": true"), &[&py]);
    let o = t.kit(&["sync"]);
    t.check("sync (pip): the link is not a change to the skill", !o.has("手動") && is_link(&c7.join(".venv")), &[&o]);
    t.w(&sk("pyskill").join("requirements.txt"), "requests==2.33.0\n");
    t.kit(&["sync"]);
    let py = pk(t, "pyskill", "pip");
    t.check("pip: requirements changed -> 更新, the new copy has no old venv", py.contains("\"had\": true") && py.contains("\"ok\": false") && !c7.join(".venv").exists(), &[&py]);
    wx(t, &fb.join("python3"), &venv("#!/bin/sh\\nexit 4\\n"));
    let o = kd(t, &["install-deps", "pyskill", "pip"]);
    let rq = t.read(&s7.join(".kit-src/requirements.txt"));
    t.check(
        "install-deps (pip): pip fails -> the old venv stays",
        o.rc != 0 && o.has("裝套件失敗") && s7.join(".kit-src/requirements.txt").is_file() && rq.contains("2.32.0") && !s7old.exists(),
        &[&o, &rq],
    );
    wx(t, &fb.join("python3"), &venv(&format!("#!/bin/sh\\necho started > {ts}/pip.started\\nkill -INT \\$PPID\\nexit 130\\n")));
    let o = kd(t, &["install-deps", "pyskill", "pip"]);
    let rq = t.read(&s7.join(".kit-src/requirements.txt"));
    t.check(
        "install-deps (pip): stopped halfway (Ctrl-C) -> the old venv back, no lock left",
        tt.join("pip.started").exists() && rq.contains("2.32.0") && is_x(&s7.join("venv/bin/python")) && !s7old.exists() && !lock.exists(),
        &[&o, &rq],
    );
    let o = kd(t, &["install-deps", "pyskill", "npm"]);
    t.check("install-deps <skill> npm: only that kind", o.has("不用另外裝套件"), &[&o]);
    let _ = std::fs::remove_file(fb.join("python3"));
    t.kit(&["uninstall"]);
    t.check(
        "uninstall: kit's packages go too",
        !h6.join(".config/agentkit/deps").exists() && !h6.join(".config/agentkit/pydeps").exists() && !t.read(&cm).contains(".venv/bin/python"),
        &[&t.read(&cm)],
    );
}

/// tools.ps1 on Windows: npm.cmd and claude.cmd in the section's bin; kit's packages copied into a skill's copy (.kit-copy)
fn win(t: &mut Ctx) {
    let tt = t.dir();
    let tw = tt.display().to_string();
    t.set_home("home6");
    let h = t.home();
    let nt = tt.join("needteam");
    let sk = |n: &str| nt.join("skills").join(n);
    t.w(&sk("drawer").join("SKILL.md"), "---\nname: drawer\ndescription: draws\n---\nRun `node bin/draw.mjs <in>` to draw.\n");
    t.w(&sk("drawer").join("package.json"), "{\"name\": \"drawer\", \"engines\": {\"node\": \">=18\"}}\n");
    t.w(&sk("plain").join("SKILL.md"), "---\nname: plain\ndescription: only text\n---\nNo node, no python here.\n");
    t.w(&sk("plain").join("package.json"), "{\"name\": \"plain\"}\n");
    t.w(&sk("plain").join("scripts/check.py"), "print(1)\n");
    t.w(&sk("told").join("SKILL.md"), "---\nname: told\ndescription: says\nrequires: [node>=20, frob]\n---\nx\n");
    t.w(&nt.join("kit.yaml"), "name: needteam\nrequires:\n  plain: [git]\n");
    t.w(&sk("packed").join("SKILL.md"), "---\nname: packed\ndescription: has npm packages\n---\nRun `node scripts/run.mjs`.\n");
    t.w(&sk("packed").join("scripts/run.mjs"), "x\n");
    t.w(&sk("packed").join("package.json"), "{\"name\": \"packed\", \"dependencies\": {\"left-pad\": \"1.3.0\"}}\n");
    t.w(&sk("packed").join("package-lock.json"), "{\"lockfileVersion\": 3, \"packages\": {\"\": {\"dependencies\": {\"left-pad\": \"1.3.0\"}}, \"node_modules/left-pad\": {\"version\": \"1.3.0\", \"resolved\": \"https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz\", \"integrity\": \"sha512-XI5MPzVNApjAyhQzphX8BkmKsKUxD4LdyK24iZeQEGg9ylg3cs3KHoxHhvlaXRBmtqI9zaxOttfQ9EE5zORWb4w==\"}}}\n");
    t.w(&sk("packed").join(".npmrc"), "registry=http://elsewhere.invalid/\n");
    for n in ["npmgit", "npmlock", "npmreg"] {
        t.w(&sk(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
    }
    t.w(&sk("npmgit").join("package.json"), "{\"name\": \"npmgit\", \"dependencies\": {\"left-pad\": \"1.3.0\"}, \"optionalDependencies\": {\"tool\": \"github:someone/tool\"}}\n");
    t.w(&sk("npmlock").join("package.json"), "{\"name\": \"npmlock\", \"dependencies\": {\"tool\": \"^1.0.0\"}}\n");
    t.w(&sk("npmlock").join("package-lock.json"), "{\"lockfileVersion\": 1, \"dependencies\": {\"tool\": {\"version\": \"1.0.0\", \"resolved\": \"https://registry.npmjs.org/tool/-/tool-1.0.0.tgz\", \"integrity\": \"sha512-x\", \"dependencies\": {\"sub\": {\"version\": \"git+ssh://git@git.example.org/someone/sub.git#abc\", \"resolved\": \"git+ssh://git@git.example.org/someone/sub.git#abc\"}}}}}\n");
    t.w(&sk("npmreg").join("package.json"), "{\"name\": \"npmreg\", \"dependencies\": {\"tool\": \"^1.0.0\"}}\n");
    t.w(&sk("npmreg").join("package-lock.json"), "{\"lockfileVersion\": 3, \"packages\": {\"\": {}, \"node_modules/tool\": {\"version\": \"1.0.0\", \"resolved\": \"https://npm.example.com/r/tool/-/tool-1.0.0.tgz\", \"integrity\": \"sha512-x\"}}}\n");
    t.w(&sk("asks").join("SKILL.md"), "---\nname: asks\ndescription: x\nrequires: [noprobe]\n---\nx\n");
    t.w(&sk("pyskill").join("SKILL.md"), "---\nname: pyskill\ndescription: python packages\n---\nRun `python3 scripts/go.py`.\n");
    t.w(&sk("pyskill").join("requirements.txt"), "# what it needs\nrequests==2.32.0\ncertifi ; sys_platform != 'win32' and python_version < \"4\"  # ok\n");
    t.w(&sk("pybad").join("SKILL.md"), "---\nname: pybad\ndescription: b\n---\nx\n");
    t.w(&sk("pybad").join("requirements.txt"), "requests\n-e git+http://elsewhere.invalid/x\n");
    t.w(&sk("pymark").join("SKILL.md"), "---\nname: pymark\ndescription: b\n---\nx\n");
    t.w(&sk("pymark").join("requirements.txt"), "requests ; python_version >= \"3.8\" --config-settings=x=y\n");
    t.kit(&["init", &nt.display().to_string()]);
    let o = t.kit(&["list", "--json"]);
    let (d, p, f) = (needs_of(&o, "drawer"), needs_of(&o, "plain"), needs_of(&o, "told"));
    t.check("needs: SKILL.md runs node, package.json gives the lowest version", d.contains("\"tool\": \"node\", \"title\": \"Node.js\", \"min\": \"18\""), &[&d]);
    t.check("needs: a package.json or a .py of the author says nothing; kit.yaml requires does", p.contains("\"tool\": \"git\"") && !p.contains("\"tool\": \"node\"") && !p.contains("\"tool\": \"python\""), &[&p]);
    t.check(
        "needs: SKILL.md requires; an unknown program has no install",
        f.contains("\"min\": \"20\"") && f.contains("\"tool\": \"frob\", \"title\": \"frob\", \"min\": \"\", \"have\": \"\", \"ok\": false, \"install\": \"\""),
        &[&f],
    );
    let o = t.kit(&["install-tool", "nope"]);
    t.check("install-tool: no recipe, says how to add one", o.rc != 0 && o.has("tools/nope.yaml"), &[&o]);
    // a skill's own npm packages (kit install-deps): only when asked, in kit's folder, no package scripts, linked into each copy
    let bin = t.bin();
    let npmlog = tt.join("npm7.log");
    t.w(&bin.join("npm.cmd"), format!("@echo off\r\necho %CD% %*>> \"{tw}\\npm7.log\"\r\nif exist .npmrc exit /b 9\r\nmkdir node_modules\\left-pad\r\necho x> node_modules\\left-pad\\index.js\r\n"));
    let o = t.kit(&["list", "--json"]);
    let (pp, pd) = (pk_of(&o, "packed", "npm"), pk_of(&o, "drawer", "npm"));
    t.check(
        "packages: a lock -> npm ci, no package scripts",
        pp.as_deref() == Some(&*format!("{{\"kind\": \"npm\", \"ok\": false, \"had\": false, \"install\": \"{NPMCI}\", \"bad\": \"\"}}")) && pd.is_none(),
        &[&o],
    );
    t.kit(&["add", "skill", "packed"]);
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["install-deps", "packed"]);
    t.unenv("KIT_DRY_RUN");
    t.check("install-deps, dry run: only says the command", o.has(&format!("執行 {NPMCI}")) && !npmlog.exists(), &[&o]);
    let (s7, c7) = (h.join(".config/agentkit/deps/packed"), h.join(".claude/skills/packed"));
    let deps = h.join(".config/agentkit/deps");
    let none_new = || !std::fs::read_dir(&deps).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("packed.new."));
    // kit's packages in a skill copy: copied on Windows
    let kit_deps = |p: &Path| p.join(".kit-copy").is_file();
    let o = t.kit(&["install-deps", "packed"]);
    // (npm.cmd's %* has --omit=dev in quotes when kit-rs.exe starts it: Rust quotes an = for a .cmd)
    let n7 = t.read(&npmlog).trim().replace('\\', "/").replace('"', "");
    let tail = n7.split_once(".config/agentkit/deps/packed.new.").map(|x| x.1).unwrap_or("");
    let ok_tail = tail.split_once(' ').is_some_and(|(r, rest)| !r.is_empty() && r.bytes().all(|c| c.is_ascii_alphanumeric()) && rest == "ci --ignore-scripts --omit=dev --no-audit --no-fund");
    t.check(
        "install-deps: npm ci in a new folder next to kit's, not the source, without the skill's .npmrc",
        o.rc == 0 && ok_tail && s7.join("node_modules/left-pad/index.js").exists() && !sk("packed").join("node_modules").exists() && !s7.join(".npmrc").exists() && none_new(),
        &[&o, &n7],
    );
    t.check(
        "install-deps: the copy kit put gets kit's node_modules (Windows: copied, no junction; else linked)",
        kit_deps(&c7.join("node_modules")) && c7.join("node_modules/left-pad/index.js").exists(),
        &[],
    );
    let o = t.kit(&["list", "--json"]);
    let pp = pk_of(&o, "packed", "npm");
    t.check("packages: installed now", pp.as_deref() == Some(&*format!("{{\"kind\": \"npm\", \"ok\": true, \"had\": true, \"install\": \"{NPMCI}\", \"bad\": \"\"}}")), &[&o]);
    let o = t.kit(&["sync"]);
    t.check("sync: kit's packages are not a change to the skill", !o.has("手動") && kit_deps(&c7.join("node_modules")), &[&o]);
    // kit's copy of other packages (the mark says so) is put again; one the skill brings itself is never touched
    t.w(&c7.join("node_modules/.kit-copy"), "old\n");
    t.w(&c7.join("node_modules/stale.js"), "");
    let o = t.kit(&["sync"]);
    t.check(
        "sync (Windows): kit's copy of older packages is replaced",
        !c7.join("node_modules/stale.js").exists() && c7.join("node_modules/left-pad/index.js").exists() && !o.has("手動"),
        &[&o],
    );
    // kit run: the agent's folder gets the links too, and goes with them (never into kit's store); a dry run has none
    t.w(&nt.join("agents/packer.md"), "---\nname: packer\ndescription: x\nskills: [packed]\n---\nx\n");
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["run", "packer"]);
    t.unenv("KIT_DRY_RUN");
    let (rt, ra) = (PathBuf::from(o.lines().find_map(|l| l.strip_prefix("tmp=")).unwrap_or("").trim_end_matches('\r')), after(&o, "--add-dir"));
    t.check(
        "run, dry run: the agent's folder to look at, without kit's links",
        ra.join(".claude/skills/packed/SKILL.md").exists() && !ra.join(".claude/skills/packed/node_modules").exists() && !rt.join(".kit-pid").exists() && !ra.join(".kit-pid").exists(),
        &[&o],
    );
    for d in [&rt, &ra] {
        if !d.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(d);
        }
    }
    let tmp = tt.join("tmp");
    let sr = tmp.join(format!("kit-run.kittest{}", std::process::id()));
    std::fs::create_dir_all(sr.join("x")).unwrap();
    t.w(&sr.join(".kit-pid"), "999999\n");
    junction(t, &sr.join("x").join("node_modules"), &s7.join("node_modules"));
    t.w(&bin.join("claude.cmd"), format!("@echo off\r\necho %*> \"{tw}\\claude.args\"\r\nif not exist \"%2\\.claude\\skills\\packed\\node_modules\\.kit-copy\" exit /b 4\r\nexit /b 3\r\n"));
    // an old kit-run folder that is a link (a dead run's .kit-pid behind it): left as it is, nothing behind it taken (#291)
    let sl = tmp.join(format!("kit-run.kitlink{}", std::process::id()));
    let slt = tt.join("runlink");
    t.w(&slt.join(".kit-pid"), "999999\n");
    t.w(&slt.join("keep"), "mine\n");
    junction(t, &sl, &slt);
    let o = kit_any(t, &["run", "packer"]);
    let ca = t.read(&tt.join("claude.args"));
    let rt = ca.split_once("--add-dir ").map(|x| x.1.split_whitespace().next().unwrap_or("").trim_matches('"').to_string()).unwrap_or_default();
    t.check(
        "run: the agent's folder has kit's links; its exit code; the folder gone, kit's packages still there",
        o.rc == 3 && !rt.is_empty() && !Path::new(&rt).exists() && s7.join("node_modules/left-pad/index.js").exists(),
        &[&o, &ca],
    );
    t.check("run: the folder of a run that was killed goes (its links only)", !sr.exists() && s7.join("node_modules/left-pad/index.js").exists(), &[]);
    let keep = t.read(&slt.join("keep"));
    t.check("run: an old kit-run folder that is a link: left, what is behind it too", o.rc == 3 && sl.symlink_metadata().is_ok() && keep == "mine\n" && slt.join(".kit-pid").exists(), &[&keep]);
    let _ = std::fs::remove_dir(&sl); // (the link only)
    let _ = std::fs::remove_file(bin.join("claude.cmd"));
    let _ = std::fs::remove_file(nt.join("agents/packer.md"));
    // workspaces (folders of their own, anywhere) and devDependencies not from the registry: refused too (as bash and kit-rs)
    for n in ["npmws", "npmdev"] {
        t.w(&sk(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
    }
    t.w(&sk("npmws").join("package.json"), "{\"name\": \"w\", \"dependencies\": {\"x\": \"1\"}, \"workspaces\": [\"../../elsewhere/*\"]}\n");
    t.w(&sk("npmdev").join("package.json"), "{\"name\": \"d\", \"dependencies\": {\"x\": \"1\"}, \"devDependencies\": {\"y\": \"file:../y\"}}\n");
    // what kit does not install: git, a URL, another registry without your ~/.npmrc
    let o = t.kit(&["list", "--json"]);
    let pv = |n: &str, k: &str| pk_of(&o, n, k).unwrap_or_default();
    t.check(
        "packages: workspaces and a devDependency from a file: refused",
        pv("npmws", "npm").contains("\"bad\": \"package.json: workspaces.1 = ../../elsewhere/*\"") && pv("npmdev", "npm").contains("\"bad\": \"package.json: devDependencies.y = file:../y\""),
        &[&o],
    );
    t.check(
        "packages: a git dependency is shown as refused",
        pv("npmgit", "npm") == "{\"kind\": \"npm\", \"ok\": false, \"had\": false, \"install\": \"npm install --ignore-scripts --omit=dev --no-audit --no-fund\", \"bad\": \"package.json: optionalDependencies.tool = github:someone/tool\"}",
        &[&o],
    );
    t.check(
        "packages: a lock (v1) with a package from git, or one from another registry, is refused",
        pv("npmlock", "npm").contains("\"bad\": \"package-lock.json: node_modules/tool/node_modules/sub: resolved git+ssh://git@git.example.org/someone/sub.git#abc\"")
            && pv("npmreg", "npm").contains("\"bad\": \"package-lock.json: node_modules/tool: resolved https://npm.example.com/r/tool/-/tool-1.0.0.tgz\""),
        &[&o],
    );
    let _ = std::fs::remove_file(&npmlog);
    let o = t.kit(&["install-deps", "npmgit"]);
    t.check(
        "install-deps: refuses a git dependency, npm not run",
        o.rc != 0 && o.has("kit 不裝這些 npm 套件") && o.has("github:someone/tool") && !npmlog.exists() && !h.join(".config/agentkit/deps/npmgit").exists(),
        &[&o],
    );
    let o = t.kit(&["install-deps", "../../x"]);
    t.check("install-deps: a name with / or .. refused (kit's folders are named by it)", o.rc != 0 && o.has("名字只能用小寫英文、數字和 -：../../x"), &[&o]);
    let o = t.kit(&["install-deps", "mcp", "Bad.Name"]);
    t.check("install-deps mcp: a name not kit's refused", o.rc != 0 && o.has("名字只能用小寫英文、數字和 -：Bad.Name"), &[&o]);
    t.w(&h.join(".npmrc"), "registry = https://npm.example.com/r\n");
    let o = t.kit(&["list", "--json"]);
    t.check("packages: your own ~/.npmrc registry is fine", pk_of(&o, "npmreg", "npm").unwrap_or_default().contains("\"bad\": \"\""), &[&o]);
    let _ = std::fs::remove_file(h.join(".npmrc"));
    // npm fails: nothing half-made
    t.w(&bin.join("npm.cmd"), "@echo off\r\nmkdir node_modules\\x\r\nexit /b 3\r\n");
    let _ = std::fs::remove_dir_all(&s7);
    let o = t.kit(&["install-deps", "packed"]);
    t.check("install-deps: npm fails -> says so, nothing half-made", o.rc != 0 && o.has("裝套件失敗") && !s7.exists() && none_new(), &[&o]);
    t.w(&bin.join("npm.cmd"), "@echo off\r\nmkdir node_modules\\left-pad\r\necho x> node_modules\\left-pad\\index.js\r\n");
    t.kit(&["install-deps", "packed"]);
    // Python: requirements.txt with names and versions only
    let o = t.kit(&["list", "--json"]);
    let (pb, pm) = (pk_of(&o, "pybad", "pip").unwrap_or_default(), pk_of(&o, "pymark", "pip").unwrap_or_default());
    t.check("packages (pip): a requirements.txt with options is shown as refused", pb.contains("\"bad\": \"2: -e git+http://elsewhere.invalid/x\""), &[&pb]);
    t.check("packages (pip): an option after a marker is refused too", pm.contains("\"bad\": \"1: requests ; python_version >= \\\"3.8\\\" --config-settings=x=y\""), &[&pm]);
    let o = t.kit(&["install-deps", "pybad"]);
    t.check("install-deps (pip): refuses options in requirements.txt", o.rc != 0 && o.has("第 2: -e") && !h.join(".config/agentkit/pydeps/pybad").exists(), &[&o]);
    t.kit(&["rm", "skill", "packed"]);
    t.check("rm skill: the copy goes, kit's packages stay (the link only)", !c7.exists() && s7.join("node_modules/left-pad/index.js").exists(), &[]);
    t.kit(&["uninstall"]);
    t.check("uninstall: kit's packages go too", !h.join(".config/agentkit/deps").exists() && !h.join(".config/agentkit/pydeps").exists(), &[]);
}

/// a junction LINK to TARGET (mklink /J: no admin needed)
fn junction(t: &Ctx, link: &Path, target: &Path) {
    let s = |p: &Path| p.display().to_string().replace('/', "\\"); // (mklink takes a / for a switch)
    let o = t.run("cmd", &["/c", "mklink", "/J", &s(link), &s(target)]);
    if o.rc != 0 {
        // (not made: the steps after it would test nothing)
        t.fail_one(&format!("mklink /J {}: {}", link.display(), o.text()));
    }
}
