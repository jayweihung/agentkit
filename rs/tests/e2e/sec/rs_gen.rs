//! kit describe, new, tools, files, used, outdated, list by kit-rs (tests/sh/rs-gen.sh; #291): each step from the same state,
//! through unix/kit (it hands them to kit-rs, a fake kit-rs in front logging its exit codes), its stdout, stderr, exit code and
//! what it changed in the state folder (kit's own and the sources in it; gtree's lines, git's own folders and outdated --diff's
//! download left out) compared with bash's, kept in tests/gold/rs-gen/ (#357). The next step goes on from kit-rs's state.
#[path = "../rs_gold.rs"]
mod g;
#[cfg(unix)]
pub use imp::run;
/// bash's gold and the fixtures (sh scripts, modes, links): unix only, as the old section
#[cfg(not(unix))]
pub fn run(t: &mut crate::ctx::Ctx) {
    t.skip("bash's gold: unix only");
}
#[cfg(unix)]
mod imp {
use crate::ctx::Ctx;
use super::g::*;
use std::path::{Path, PathBuf};

/// the state folders: T the section's, P the one a step runs on, SR the state between steps
struct Gen {
    t_dir: PathBuf,
    p: PathBuf,
    sr: PathBuf,
    f: PathBuf,
    fb: PathBuf,
    tfb: PathBuf,
    kit: PathBuf,
    pid: u32,
    sid: &'static str,
    ptp: PathBuf,
    pd_name: String,
    home: PathBuf,
}

const SID: &str = "0a1b2c3d-9999-4444-3333-444455556666";

fn x(p: &Path) {
    chmod(p, 0o755);
}
/// a script FILE of TEXT that runs
fn script(p: &Path, text: &str) {
    w(p, text);
    x(p);
}
/// cu: a Claude user line
fn cu(content: &str, time: &str, extra: &str) -> String {
    format!("{{\"parentUuid\":\"p\",\"isSidechain\":false,\"promptId\":\"i\",\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{content}}},\"uuid\":\"u\",\"timestamp\":\"2026-11-13T{time}\"{extra}}}\n")
}
/// ca: a Claude assistant line
fn ca(content: &str, time: &str) -> String {
    format!("{{\"parentUuid\":\"p\",\"isSidechain\":false,\"message\":{{\"content\":[{content}]}},\"type\":\"assistant\",\"uuid\":\"u\",\"timestamp\":\"2026-11-13T{time}\"}}\n")
}
fn tu(name: &str, path: &str) -> String {
    format!("{{\"type\":\"tool_use\",\"id\":\"x\",\"name\":\"{name}\",\"input\":{{\"file_path\":\"{path}\"}}}}")
}
fn mu(name: &str) -> String {
    format!("{{\"type\":\"tool_use\",\"id\":\"x\",\"name\":\"mcp__{name}\",\"input\":{{}}}}")
}

impl Gen {
    /// gt DIR: gtree's lines but git's own folders, outdated --diff's download, list --json's and list --pid's caches, this
    /// run's kit run marker
    fn gt(&self, gd: &Gold, dir: &Path) -> String {
        let run = format!("conf/run/{}", self.pid);
        gd.tree(dir)
            .lines()
            .filter(|l| {
                let n = l.get(2..).unwrap_or("").split(' ').next().unwrap_or("");
                !(n.split('/').any(|c| c == ".git")
                    || n.strip_prefix("conf/cache/outdated/").is_some_and(|r| r.find('/').is_some_and(|i| i > 0))
                    || n.starts_with("conf/cache/list-")
                    || n.starts_with("conf/cache/used/")
                    || n == run)
            })
            .map(|l| format!("{l}\n"))
            .collect()
    }
    /// gsrc: (kit list --json) a third source, a git repo of its own (commits, changes not committed; a skill that needs
    /// programs and packages, an MCP with a package and a variable, a plugin with hooks, skills, commands, agents and MCP)
    fn gsrc(&self, t: &Ctx) {
        let gg = self.p.join("src/gsrc");
        if gg.is_dir() {
            return;
        }
        w(gg.join("kit.yaml"), "name: gsrc\npush: direct\nrequires:\n  gs: [plainv>=9]\n  gp: [python]\n");
        w(gg.join("rules/g1.md"), "# G one\n");
        w(gg.join("skills/gs/SKILL.md"), "---\nname: gs\ndescription: G skill\nrequires: [git>=2.50, \"frob >= 1.2\", node>=16]\n---\nRun node --flag -x scripts/x.mjs, then python3 -m http.server\n");
        w(gg.join("skills/gs/package.json"), "{\"name\": \"gs\", \"dependencies\": {\"left-pad\": \"^1.3.0\"}, \"engines\": {\"node\": \">=18.2\"}}\n");
        w(gg.join("skills/gs/requirements.txt"), "requests==2.31.0\n");
        w(gg.join("mcp/gm.yaml"), "command: npx\nargs:\n  - -y\n  - \"@acme/gm@1.2.3\"\nenv:\n  GM_TOKEN: ${GM_TOKEN}\nrequires: [twol>=1, Bad]\n");
        w(gg.join("plugins/gp/.claude-plugin/plugin.json"), "{\"name\": \"gp\", \"description\": \"G plugin\"}\n");
        w(gg.join("plugins/gp/hooks/h.json"), "{\"hooks\": {\"x\": [{\"command\" : \"node run.js\"}]}}\n");
        w(gg.join("plugins/gp/.mcp.json"), "{\"mcpServers\": {\"two\": {}, \"one\": {}}}\n");
        w(gg.join("plugins/gp/commands/do.md"), "c\n");
        w(gg.join("plugins/gp/agents/ag.md"), "a\n");
        for n in ["b", "a"] {
            w(gg.join(format!("plugins/gp/skills/{n}/SKILL.md")), format!("---\nname: {n}\ndescription: x\n---\n"));
        }
        w(gg.join("skills/pt-review/SKILL.md"), "---\nname: pt-review\ndescription: reviews\n---\nx\n");
        let g = |cd: &str, args: &[&str]| {
            let mut c = cmd(t, "git");
            c.env("GIT_AUTHOR_DATE", "@1796700000 +0000").env("GIT_COMMITTER_DATE", format!("@{cd} +0000"));
            c.arg("-C").arg(&gg).args(["-c", "user.name=a", "-c", "user.email=a@a", "-c", "core.hooksPath=/dev/null"]).args(args);
            quiet(c);
        };
        g("1796700000", &["init", "-q"]);
        g("1796700000", &["add", "-A"]);
        g("1796700000", &["commit", "-qm", "first one"]);
        add(gg.join("rules/g1.md"), "more\n");
        add(gg.join("skills/gs/SKILL.md"), "more\n");
        g("1796700100", &["commit", "-qam", "second\twith tab"]);
        add(gg.join("skills/gs/SKILL.md"), "again\n");
        g("1796800000", &["commit", "-qam", "third"]);
        w(gg.join("skills/gs/notes.md"), "x\n");
        w(gg.join("rules/new1.md"), "# new one\n");
        add(self.p.join("conf/machine.yaml"), format!("  - {}\n", s(&gg)));
    }
    /// here: (kit list --json --dir) the work folder's own and what kit does not manage in it
    fn here(&self) {
        let wd = self.p.join("work/pt");
        w(wd.join(".agentkit"), "skill:s1\nskill:ls1\nplugin:pg\nmcp:m1\n");
        w(wd.join("CLAUDE.md"), "# Here rule\nx\n");
        w(wd.join("AGENTS.md"), "<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n<!-- agentkit:end -->\n\n");
        w(wd.join(".claude/rules/r1.md"), "# R one\n");
        for x in [".claude/skills/ls1", ".claude/skills/ls2", ".agents/skills/as1", ".omp/skills/os1"] {
            let n = x.rsplit('/').next().unwrap();
            w(wd.join(x).join("SKILL.md"), format!("---\nname: {n}\ndescription: d {n}\n---\n"));
        }
        w(wd.join(".omp/RULES.md"), "# omp rules\n");
        w(wd.join(".mcp.json"), "{\"mcpServers\": {\"m1\": {}, \"m2\": {}}}\n");
        w(wd.join(".claude/mcp.json"), "{\"mcpServers\": {\"o1\": {}}}\n");
        w(wd.join(".codex/config.toml"), "[mcp_servers.cx1]\ncommand = \"x\"\n");
        let ws = s(&wd);
        add(self.p.join("conf/state.tsv"), format!("dir:{ws}:plugin.claude\tpg\tx\ndir:{ws}:plugin.omp\tother\tx\ndir:{ws}:ver\tclaude:skill:s1\tffff0000 1800000000 m\n"));
        w(self.home.join(".claude/skills/us1/SKILL.md"), "---\nname: us1\ndescription: mine\n---\n");
        w(self.home.join(".agents/skills/kitone/SKILL.md"), "---\nname: kitone\n---\n");
        add(self.p.join("conf/state.tsv"), "skill\tkitone\th\n");
    }
    /// runk: one step on a copy of SR at P (kit-rs's side), its out, err, code and the state it left (moved to T/s.r)
    fn runk(&self, t: &Ctx, env: &str, args: &[String]) -> (Vec<u8>, Vec<u8>, i32) {
        let p = &self.p;
        rm_rf(p);
        cp_r(&self.sr, p);
        for e in std::fs::read_dir(p.join("conf/cache")).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("list-") {
                rm_rf(&e.path());
            }
        }
        let ev: Vec<&str> = if env == "-" { vec![] } else { env.split(';').collect() };
        let mut cd = self.t_dir.clone();
        let mut ee: Vec<(String, String)> = Vec::new();
        for x in &ev {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match k {
                "RM" => {
                    let _ = std::fs::remove_file(p.join(v));
                }
                "PUT" => w(p.join(v), ""),
                "CD" => cd = p.join(v),
                "BADZH" => w(p.join("src/team/descriptions-zh.txt"), "skill:s1\tdeadbeef0000\t舊的\r\nskill:s1\tbad\nrule:x\ty\n"),
                "ALLOW" => add(p.join("src/team/kit.yaml"), if v == "1" { "allowed_hosts: [other.example]\n" } else { "allowed_hosts: [Other.example, pypi.test]\n" }),
                "ROSTER" => w(p.join("home/.claude/daemon/roster.json"), format!("{{\"workers\":[{{\"pid\":5555,\"sessionId\":\"{}\",\"cwd\":\"{}\"}}]}}\n", self.sid, s(&self.ptp))),
                "BADRULE" => w(p.join("src/team/rules/latin1.md"), b"# caf\xe9\n"),
                "NUL" => {
                    w(p.join("src/team/tools/nulv.yaml"), "name: nulv\nbin: [nulv]\n");
                    let _ = std::fs::copy(self.f.join("nulv"), self.fb.join("nulv"));
                }
                "GSRC" => self.gsrc(t),
                "HERE" => self.here(),
                "CLSESS" => {
                    let _ = std::fs::copy(p.join("home/.claude/sessions/4242.json"), p.join("home/.claude/sessions/999999999.json"));
                }
                "RUN" => {
                    w(p.join(format!("conf/run/{}", self.pid)), "helper\n");
                    w(p.join("conf/run/999999"), "x\n");
                    w(p.join("conf/run/abc"), "y\n");
                }
                "BLK" => {
                    let (sp, wk) = (s(p), s(&p.join("work")));
                    w(
                        p.join("conf/blocked.tsv"),
                        format!("claude\tskill\ts1\taccount\t-\t{sp}/src/team/skills/s1\nomp\trule\trule\tfolder\t{wk}\t{sp}/src/team/rules/security.md\ncodex\tmcp\tgone\tfolder\t{wk}\t{sp}/nothere.toml\nclaude\t\tx\t\taccount\t-\t{sp}/src/team\ncodex\tskill\tlast\taccount\t-\t{sp}/src/team"),
                    );
                }
                "SIGN" => {
                    w(p.join("appr/approved.txt"), "serial: 007\nskill-a abc123\n# c d\nbad one two\nfoo\tbar\r\nserial: 9\n");
                    add(p.join("conf/state.tsv"), format!("sign\tapprovals\t{}/appr\n", s(p)));
                }
                "VERS" => add(
                    p.join("conf/state.tsv"),
                    "ver\tcodex:skill:s1\tab 1900000000 m\nver\tcodex:skill:pt-review\tcd 1900000000 m\nver\tclaude:skill:pt-review\tef 1900000000 m\nver\tclaude:skill:s1\tabcd1234 1700000000 m\nver\tcodex:rule:security\t- 1700000001 =\nver\tomp:skill:s1\tx\nver\tclaude:agent:helper\tab 1 =\nheld\tskill:s1\t1\nseen\tskill:s1\t1\nseen\trule:security\t\nclaude_mcp\taccount\tplugin\n",
                ),
                // TAILN=N: KIT_CTX_TAIL the log's last N lines and 5 bytes (as tests/sh/files.sh)
                "TAILN" => {
                    let b = rd(p.join(format!("home/.claude/projects/{}/{}.jsonl", self.pd_name, self.sid)));
                    ee.push(("KIT_CTX_TAIL".into(), (tail_bytes(&b, v.parse().unwrap_or(0)) + 5).to_string()));
                }
                _ => ee.push((k.to_string(), v.to_string())),
            }
        }
        let mut dirs: Vec<&Path> = vec![&self.f, &self.fb];
        if matches!(args[0].as_str(), "tools" | "list") {
            dirs.insert(0, &self.tfb);
        }
        let mut c = cmd(t, &self.kit);
        c.env("KIT_PROBE_WAIT", "30").env("AGENTKIT_CONFIG", p.join("conf")).env("PATH", path_with(t, &dirs)).env("KIT_RS", self.f.join("kit-rs")).envs(ee).args(args).current_dir(&cd);
        let r = run_in(c, &self.t_dir.join(".o"));
        let sr = self.t_dir.join("s.r");
        rm_rf(&sr);
        let _ = std::fs::rename(p, &sr);
        (r.out, r.err, r.rc)
    }
}

/// the bytes of B's last N lines (tail -n N)
fn tail_bytes(b: &[u8], n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let end = if b.last() == Some(&b'\n') { b.len() - 1 } else { b.len() };
    let mut k = 0;
    for i in (0..end).rev() {
        if b[i] == b'\n' {
            k += 1;
            if k == n {
                return b.len() - i - 1;
            }
        }
    }
    b.len()
}
/// a program's full path on PATH (command -v)
fn which(n: &str) -> String {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join(n)).find(|p| p.is_file()).map(|p| s(&p)).unwrap_or_else(|| n.into())
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("bash's gold: unix only");
    }
    let Some(mut gd) = Gold::load(t, "rs-gen") else { return t.skip("no gold for this OS (tests/gold/rs-gen)") };
    umask022();
    let td = t.dir();
    let (f, fb) = (td.join("gfake"), td.join("gbin"));
    let rs_exit = td.join("rs-exit");
    // ---------- the fakes: kit-rs that logs its exit code; programs kit tools looks at ----------
    script(&f.join("kit-rs"), &format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1 $2\" >> \"{}\"\nexit $s\n", s(&t.kit_rs()), s(&rs_exit)));
    script(&fb.join("frob"), "#!/bin/sh\necho \"frob version 1.2.3 (build 7.8)\"\n");
    script(&fb.join("plainv"), "#!/bin/sh\necho \"no number here\" >&2\n");
    script(&fb.join("twol"), "#!/bin/sh\necho \"first 2\nthen v3.4.5-rc1\"\n");
    script(&fb.join("brew"), "#!/bin/sh\nexit 0\n");
    script(&f.join("nulv"), "#!/bin/sh\nprintf \"a\\0b 1.2\\n\"\n");
    let da = if cfg!(target_os = "linux") { "-d @$KIT_RS_NOW" } else { "-r $KIT_RS_NOW" };
    script(&f.join("date"), &format!("#!/bin/sh\ncase \"$1\" in +*) [ -n \"$KIT_RS_NOW\" ] && exec /bin/date {da} \"$@\";; esac\nexec /bin/date \"$@\"\n"));
    w(&rs_exit, "");
    // kit tools' node, git and python: fakes of their own (git's --version only: unix/kit asks git for its own commit)
    let tfb = td.join("gtools");
    for (n, v) in [("node", "v22.1.0"), ("python3", "Python 3.11.2"), ("python", "Python 3.11.2")] {
        script(&tfb.join(n), &format!("#!/bin/sh\necho \"{v}\"\n"));
    }
    script(&tfb.join("git"), &format!("#!/bin/sh\n[ \"$*\" = --version ] && {{ echo \"git version 2.40.1\"; exit 0; }}\nexec \"{}\" \"$@\"\n", which("git")));

    // ---------- the state: two sources (one with descriptions-zh.txt, tools), machine.yaml ----------
    let p = td.join("gstate");
    let s0 = td.join("gstate0");
    let (ts, ps) = (s0.join("src/team"), s0.join("src/plain"));
    w(ts.join("rules/security.md"), "# Security rule  \r\n\nbody\n");
    w(ts.join("rules/plain.md"), "no heading\n#notone\n");
    w(ts.join("rules/cn.md"), "# 已經是中文\n");
    w(ts.join("rules/tabby.md"), "#   tabs\there \n");
    w(ts.join("skills/s1/SKILL.md"), "---\nname: s1\ndescription: Does \"one\" thing\n---\nx\n");
    w(ts.join("skills/zh/SKILL.md"), "---\nname: zh\ndescription: 中文的說明\n---\n");
    w(ts.join("skills/crlf/SKILL.md"), "---\r\nname: crlf\r\ndescription: CR LF one\r\n---\r\n");
    w(ts.join("skills/nofm/SKILL.md"), "name: nofm\ndescription: not front matter\n");
    w(ts.join("mcp/m1.yaml"), "name: m1\ndescription: An MCP\ndescription: second\ncommand: x\n");
    w(ts.join("mcp/m2.yaml"), "command: y\n");
    w(ts.join("agents/helper.md"), "---\nname: helper\ndescription:\n  - first of a list\n  - second\n---\n");
    w(ts.join("plugins/pg/.claude-plugin/plugin.json"), "{\"name\": \"pg\", \"description\": \"A \\\"plugin\\\" with a \\\\ and \\/ slash\"}\n");
    w(ps.join("skills/s1/SKILL.md"), "---\nname: s1\ndescription: the plain one\n---\n");
    w(ps.join("rules/p1.md"), "# Plain source rule\n");
    w(ts.join("tools/frob.yaml"), "name: frob\ntitle: Frob\nbin: [frob]\ninstall:\n  mac: [brew frob]\n  linux: [\"sh -c evil\", brew frob]\n  windows: [winget Frob.Frob]\n");
    w(ts.join("tools/plainv.yaml"), "name: plainv\nbin: [nothere, plainv]\ninstall:\n  linux: [pip plainv-pkg]\n  mac: [pip plainv-pkg]\n");
    w(ts.join("tools/twol.yaml"), "name: twol\nbin: twol\ninstall:\n  linux: [scoop twol, apt twol]\n  mac: [scoop twol]\n");
    w(ts.join("tools/Bad_Name.yaml"), "name: x\n");
    w(ps.join("tools/node.yaml"), "name: node\ninstall:\n  linux: [scoop node]\n");
    w(ps.join("tools/frob2.yaml"), "name: frob2\nbin: [frob]\n");
    w(s0.join("work/withkit/kit.yaml"), "name: here\n");
    w(s0.join("conf/machine.yaml"), format!("sources:\n  - {}/src/team\n  - {}/src/plain\n", s(&p), s(&p)));
    // (kit files, kit used: a Claude with a sub-agent, turns and uses; Codex patches and uses; omp; a Claude only the daemon knows)
    let h = s0.join("home");
    let hp = p.join("home");
    let pt = s0.join("work/pt");
    let ptp = p.join("work/pt");
    let ptps = s(&ptp);
    mkdir(pt.join("sub"));
    mkdir(h.join(".claude/sessions"));
    w(ts.join("plugins/pt/.claude-plugin/plugin.json"), "{\"name\":\"pt\"}\n");
    w(ts.join("plugins/pt/skills/pt-review/SKILL.md"), "---\nname: pt-review\ndescription: r\n---\nx\n");
    for n in ["a", "b", "c", "d", "e", "f", "g", "old"] {
        w(pt.join(format!("{n}.txt")), "x\n");
    }
    let pdn: String = ptps.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let pd = h.join(".claude/projects").join(&pdn);
    mkdir(pd.join(SID).join("subagents"));
    w(h.join(".claude/sessions/4242.json"), format!("{{\"pid\":4242,\"sessionId\":\"{SID}\",\"cwd\":\"{ptps}\"}}\n"));
    let mut l = String::new();
    l += &ca(&tu("Read", &format!("{ptps}/old.txt")), "00:30:00.000Z");
    l += &cu(r#""<system-reminder>\nSECRET\n</system-reminder>\n  第一個  問題\n\n請看 \"q\" 和 \\ 這個""#, "01:00:00.500Z", "");
    l += &ca(&format!("{},{},{{\"type\":\"tool_use\",\"id\":\"n\",\"name\":\"NotebookEdit\",\"input\":{{\"notebook_path\":\"./sub/./nb.ipynb\"}}}}", tu("Read", &format!("{ptps}/a.txt")), tu("Edit", "b.txt")), "01:00:05.000Z");
    l += &cu(r#"[{"tool_use_id":"x","type":"tool_result","content":[{"type":"text","text":"SECRET"}]}]"#, "01:00:06.000Z", "");
    l += &format!("{{\"type\":\"api-request\",\"messages\":[{{\"type\":\"assistant\",\"content\":[{}]}}]}}\n", tu("Write", &format!("{ptps}/api.txt")));
    l += &cu(r#""SECRET meta""#, "01:20:00.000Z", ",\"isMeta\":true");
    l += &cu(r#""<command-name>/model</command-name>""#, "01:25:00.000Z", "");
    l += &cu(r#"[{"type":"text","text":"[Request interrupted by user]"}]"#, "01:26:00.000Z", "");
    l += &ca(&tu("Write", "c.txt"), "01:30:00.000Z");
    l += &cu(r#"[{"type":"image","source":{"type":"base64","data":"AAAA"}},{"type":"text","text":"<hc from=\"home/t1p\">一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十</hc>"}]"#, "02:00:00.000+08:00", "");
    l += &ca(&format!("{},{},{},{}", tu("Edit", &format!("{ptps}/a.txt")), tu("Write", &format!("{ptps}/gone.txt")), tu("Read", &format!("{ptps}/gone2.txt")), tu("Write", "~/x.txt")), "02:00:10.000Z");
    l += &cu(r#""x""#, "03:00:00.000Z", "");
    l += &cu(r#""line1\u0007\n\n\tline2\b   end \u00e9\ud83d\ude00 第一第二第三第四第五第六第七第八第九第十""#, "04:00:00.000Z", "");
    l += &cu(r#"[{"type":"text","text":"Base directory for this skill: /h/.claude/skills/brainstorming/\n\n# B"}]"#, "04:00:01.000Z", ",\"isMeta\":true");
    l += &ca(&format!("{},{},{},{}", mu("kit-ping__ping"), mu("plugin_kit-mcp-ab12_srv__go"), mu("plugin_kit-mcp_two__go"), tu("Read", "d.txt")), "04:00:30.000Z");
    l += "not json at all\n\n";
    w(pd.join(format!("{SID}.jsonl")), &l);
    let ay = pd.join(SID).join("subagents/agent-y.jsonl");
    w(
        &ay,
        format!(
            "{}\n{}\n{}\n{}\n",
            r#"{"isSidechain":true,"agentId":"y","type":"user","message":{"role":"user","content":"sub prompt"},"timestamp":"2026-11-13T01:10:00.000Z"}"#,
            format!("{{\"isSidechain\":true,\"message\":{{\"content\":[{{\"id\":\"s1\",\"input\":{{\"file_path\":\"{ptps}/e.txt\"}},\"name\":\"Read\",\"type\":\"tool_use\"}}]}},\"type\":\"assistant\",\"timestamp\":\"2026-11-13T01:10:00.000Z\"}}"),
            r#"{"isSidechain":true,"agentId":"z","type":"user","message":{"role":"user","content":[{"type":"text","text":"Base directory for this skill: /h/.claude/plugins/cache/kit/pt/1.0/skills/pt-review\n\nx"}]},"isMeta":true,"timestamp":"2026-11-13T02:30:00.000Z"}"#,
            format!("{{\"isSidechain\":true,\"message\":{{\"content\":[{}]}},\"type\":\"assistant\",\"timestamp\":\"2026-11-13T04:00:00.000Z\"}}", tu("Read", &format!("{ptps}/f.txt"))),
        ),
    );
    {
        let mut c = cmd(t, "touch");
        c.args(["-d", "2026-11-13 05:00"]).arg(&ay);
        if quiet(c) != 0 {
            let mut c = cmd(t, "touch");
            c.args(["-t", "202611130500"]).arg(&ay);
            quiet(c);
        }
    }
    {
        let g = |args: &[&str]| {
            let mut c = cmd(t, "git");
            c.env("GIT_AUTHOR_DATE", "@1796700000 +0000").env("GIT_COMMITTER_DATE", "@1796700000 +0000").args(args).current_dir(&pt);
            quiet(c)
        };
        g(&["init", "-q"]);
        g(&["add", "-A"]);
        g(&["-c", "user.name=a", "-c", "user.email=a@a", "commit", "-qm", "x"]);
        g(&["mv", "old.txt", "old2.txt"]);
        add(pt.join("b.txt"), "y\n");
        w(pt.join("new.txt"), "n\n");
    }
    mkdir(pt.join("cx"));
    let ro = h.join(".codex/sessions/2026/11/13/rollout-2026-11-13T05-00-00-c9.jsonl");
    let mut l = String::new();
    l += &format!("{{\"timestamp\":\"2026-11-13T05:00:00.000Z\",\"type\":\"session_meta\",\"payload\":{{\"id\":\"c9\",\"cwd\":\"{ptps}/cx\"}}}}\n");
    l += "{\"timestamp\":\"2026-11-13T05:00:00.200Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"user_message\",\"message\":\"<environment_context>SECRET</environment_context>\",\"kind\":\"environment_context\"}}\n";
    l += "{\"timestamp\":\"2026-11-13T05:00:01.000Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"user_message\",\"message\":\"fix it\",\"images\":[]}}\n";
    l += "{\"timestamp\":\"2026-11-13T05:00:01.001Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"item_completed\",\"item\":{\"type\":\"UserMessage\",\"id\":\"m\",\"content\":[{\"type\":\"text\",\"text\":\"fix it\"}]}}}\n";
    l += r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: a.txt\n@@\n-x\n+SECRET\n*** End Patch\n","call_id":"c1"}}"#;
    l += "\n";
    l += &format!(r#"{{"type":"response_item","payload":{{"type":"function_call","name":"shell","arguments":"{{\"command\":[\"apply_patch\",\"*** Begin Patch\\n*** Add File: {ptps}/cx/new.txt\\n+x\\n*** Update File: sub/c.txt\\n*** Move to: sub/c2.txt\\n*** End Patch\\n\"]}}","call_id":"c2"}}}}"#);
    l += "\n";
    l += r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"exec","input":"cat /h/.codex/skills/pt-review/SKILL.md; wc /h/.agents/skills/foo/SKILL.md /h/skills/pt-review/SKILL.md","call_id":"c5"}}"#;
    l += "\n";
    l += &format!(r#"{{"type":"event_msg","payload":{{"type":"item_completed","item":{{"type":"FileChange","id":"e1","changes":{{"{ptps}/cx/nb.ipynb":{{"type":"update","unified_diff":"\"x\":{{\"type\":\"add\"}} SECRET","move_path":null}},"{ptps}/cx/g.txt":{{"type":"add","content":"SECRET"}}}},"status":"completed"}}}}}}"#);
    l += "\n";
    l += &format!(r#"{{"type":"event_msg","payload":{{"type":"patch_apply_end","call_id":"c4","changes":{{"{ptps}/cx/d.txt":{{"delete":{{"content":"SECRET"}}}},"x":{{"path":"{ptps}/cx/p.txt","kind":{{"type":"add"}}}},"y":{{"move_path":"{ptps}/cx/m.txt"}}}}}}}}"#);
    l += "\n";
    l += "{\"type\":\"event_msg\",\"payload\":{\"type\":\"item_completed\",\"item\":{\"type\":\"McpToolCall\",\"id\":\"m1\",\"server\":\"kit-ping\",\"tool\":\"ping\"}}}\n";
    l += "{\"type\":\"event_msg\",\"payload\":{\"type\":\"mcp_tool_call_end\",\"call_id\":\"m2\",\"invocation\":{\"server\":\"old-srv\",\"tool\":\"t\"}}}\n";
    l += r#"{"timestamp":"2026-11-13T05:10:00.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"n","content":[{"type":"text","text":"再來\n一個"}]}}}"#;
    l += "\n";
    w(&ro, &l);
    w(h.join(".omp/agent/sessions/z/s8.jsonl"), format!("{{\"type\":\"session\",\"version\":3,\"id\":\"s8\",\"cwd\":\"{ptps}/om\"}}\n"));
    // (kit outdated: an author's repo here, a lock with each case; a source whose maintainers are others)
    let up = s0.join("up");
    w(up.join("skills/foo/SKILL.md"), "v1\n");
    w(up.join("skills/bar/SKILL.md"), "b1\n");
    w(up.join("LICENSE"), "MIT\n");
    let gc = |args: &[&str]| {
        let mut c = cmd(t, "git");
        c.env("GIT_AUTHOR_DATE", "@1796700000 +0000").env("GIT_COMMITTER_DATE", "@1796700000 +0000").arg("-C").arg(&up).args(["-c", "user.name=a", "-c", "user.email=a@a"]).args(args);
        capture(c)
    };
    gc(&["init", "-q"]);
    gc(&["add", "-A"]);
    gc(&["commit", "-qm", "v1"]);
    let v1 = gc(&["rev-parse", "HEAD"]);
    gc(&["tag", "v1tag"]);
    w(up.join("notes.txt"), "n\n");
    gc(&["add", "-A"]);
    gc(&["commit", "-qm", "notes"]);
    add(up.join("skills/foo/SKILL.md"), "v2\n");
    gc(&["add", "-A"]);
    gc(&["commit", "-qm", "v2"]);
    let v3 = gc(&["rev-parse", "HEAD"]);
    let pp = s(&p);
    w(ts.join("kit.yaml"), format!("name: team\ncollect_sources: [file://{pp}/up, \"file://{pp}/nothere/\"]\n"));
    w(
        ts.join("third_party.lock"),
        format!(
            "# name\turl\tpath\tref\tcommit\tlicense\tday\nfoo\tfile://{pp}/up\tskills/foo\t-\t{v1}\tMIT\t2026-01-01\nbar\t\tfile://{pp}/up\tskills/bar\t-\t{v1}\tMIT\t2026-01-01\nbaz\tfile://{pp}/up.git\t./skills/bar\t-\t{v3}\tMIT\t2026-01-01\ntagged\tfile://{pp}/up\tskills/foo\tv1tag\t{v1}\tMIT\t2026-01-01\nwhole\tfile://{pp}/up\t.\t-\t{v1}\tMIT\t2026-01-01\ngone\tfile://{pp}/nothere/x\tx\t-\tabc\tMIT\t2026-01-01\nna\thttps://example.com/x/y\tx\t-\tabc\tMIT\t2026-01-01\nevil\tfile://{pp}/up\tskills/foo\t-\t--output={pp}/pwned-o\tMIT\t2026-01-01\n\nlast\tfile://{pp}/up\tskills/foo\t-\t{v1}\tMIT\t2026-01-01"
        ),
    );
    w(ps.join("kit.yaml"), "name: plain\nmaintainers: [someone-else]\n");
    w(ps.join("third_party.lock"), format!("x\tfile://{pp}/up\tskills/foo\t-\t{v1}\n"));
    // (kit new --from: a skill folder with what kit takes and leaves; a rule, an MCP, an agent as files)
    let fx = td.join("gfrom");
    w(fx.join("sk/SKILL.md"), "---\nname: sk\ndescription: from a folder\n---\nRun scripts/go.sh\n");
    w(fx.join("sk/ref/more.md"), "r\n");
    w(fx.join("sk/scripts/go.sh"), "s\n");
    w(fx.join("sk/scripts/__pycache__/x.pyc"), "c\n");
    w(fx.join("sk/LICENSE"), "l\n");
    w(fx.join("sk/README.md"), "r\n");
    w(fx.join("sk/.git/HEAD"), "g\n");
    w(fx.join("sk/data.json"), "d\n");
    ln_s("ref/more.md", fx.join("sk/linked.md"));
    w(fx.join("sk/.DS_Store"), "x\n");
    w(fx.join("plainsk/SKILL.md"), "---\nname: plainsk\ndescription: no scripts\n---\nx\n");
    w(fx.join("plainsk/scripts/a.sh"), "s\n");
    w(fx.join("files/fr.md"), "# A rule from a file\n");
    w(fx.join("files/fr2.md"), "# Another\n");
    w(fx.join("files/mm.yaml"), "command: x\n");
    w(fx.join("files/mm.txt"), "command: x\n");
    ln_s("fr.md", fx.join("files/lk.md"));
    // (kit new mcp --config: pasted setups; a fake npm that says the newest versions)
    script(
        &fb.join("npm"),
        "#!/bin/sh\n[ \"$1\" = view ] || exit 1\ncase $2 in *@^1) printf \"%s\\n\" \"r@1.2.0 '1.2.0'\" \"r@1.10.1 '1.10.1'\" \"r@1.10.1-rc.1 '1.10.1-rc.1'\";; *@nope) ;; *) echo 9.8.7;; esac\n",
    );
    let mc = td.join("gmcp");
    w(mc.join("two.json"), "{\"mcpServers\": {\"GitHub Server\": {\"command\": \"npx\", \"args\": [\"-y\", \"@acme/server-gh\"], \"env\": {\"GITHUB_TOKEN\": \"ghp_Zq7Lm2Xc9Vb4Nn8Kk3Jj6Hh1\", \"LOG\": \"info\"}},\n \"web\": {\"type\": \"http\", \"url\": \"https://mcp.example.com/mcp\", \"headers\": {\"Authorization\": \"Bearer tokVal-9f8e7d\"}}}}\n");
    w(mc.join("c1.txt"), b"\xef\xbb\xbf# a comment\nclaude mcp add ranged -- npx -y rng-srv@^1\n");
    w(mc.join("c2.txt"), "claude mcp add gone -- npx -y gone-srv@nope\n");
    w(mc.join("bad.json"), "{\"mcpServers\": {\"a\": {\"command\": \"x\"}, ");
    w(mc.join("empty.txt"), "  \n# only\n");
    script(&fb.join("curl"), &format!("#!/bin/sh\nfor a; do u=$a; done\necho \"$*\" >> \"{}/curl.log\"\ncase $u in *pysrv*) echo '{{\"info\": {{\"version\": \"3.1.4\"}}}}';; *) exit 22;; esac\n", s(&td)));
    w(mc.join("py.txt"), "claude mcp add pyone -- uvx pysrv\n");
    w(mc.join("py2.txt"), "claude mcp add pytwo -- uvx nopkg\n");
    w(mc.join("c4.toml"), "[mcp_servers.tomly]\ncommand = \"uvx\"\nargs = [\"tomly-srv==1.0.0\"]\n");
    let sr = td.join("gsr");
    cp_r(&s0, &sr);

    // ---------- the steps: "ENV;ENV" and ARGS (CD=dir: run there, in the state; RM=f, PUT=f: a file of the state taken out, made empty) ----------
    let pid = std::process::id();
    let (fxs, mcs, tds, hps) = (s(&fx), s(&mc), s(&td), s(&hp));
    let st = |e: &str, a: &[&str]| (e.to_string(), a.iter().map(|x| x.to_string()).collect::<Vec<String>>());
    let hpe = format!("HOME={hps}");
    let hpe7 = format!("HOME={hps};TAILN=7");
    let hpr = format!("HOME={hps};ROSTER=1");
    let hpc = format!("HOME={hps};KIT_RS_NOW=1800000000;CLSESS=1");
    let hpu = format!("HOME={hps};KIT_RS_NOW=1800000000;RUN=1");
    let hpn = format!("HOME={hps};KIT_RS_NOW=1800000000");
    let (cx, sub, om) = (format!("{ptps}/cx"), format!("{ptps}/sub"), format!("{ptps}/om"));
    let pidv = pid.to_string();
    let f_ = |n: &str| format!("{fxs}/{n}");
    let m_ = |n: &str| format!("{mcs}/{n}");
    let nothere = format!("{pp}/nothere");
    let tnone = format!("{tds}/none");
    let steps: Vec<(String, Vec<String>)> = vec![
        st("-", &["describe", "--todo"]),
        st("-", &["describe", "skill", "s1", "一個技能"]),
        st("-", &["describe", "--todo"]),
        st("-", &["describe", "skill", "s1", "  換成\t新的\r說明  "]),
        st("-", &["describe", "rule", "security", "安全規則"]),
        st("-", &["describe", "plugin", "pg", "外掛"]),
        st("-", &["describe", "mcp", "m1", "MCP 的說明"]),
        st("-", &["describe", "agent", "helper", "幫手"]),
        st("-", &["describe", "skill", "crlf", "換行"]),
        st("-", &["describe", "--todo"]),
        st("QUIET=1", &["describe", "rule", "tabby", "有 tab"]),
        st("-", &["describe", "rule", "plain", "沒有標題"]),
        st("-", &["describe", "skill", "nofm", "x"]),
        st("-", &["describe", "mcp", "m2", "x"]),
        st("-", &["describe", "skill", "nosuch", "x"]),
        st("-", &["describe", "frob", "s1", "x"]),
        st("-", &["describe", "skill", "s1", "   "]),
        st("-", &["describe", "skill", "s1"]),
        st("-", &["describe"]),
        st("-", &["describe", "--todo", "x"]),
        st("PUT=src/team/rules/security.md", &["describe", "--todo"]),
        st("BADRULE=1", &["describe", "--todo"]),
        st("RM=conf/machine.yaml", &["describe", "--todo"]),
        st("RM=conf/machine.yaml", &["describe", "skill", "s1", "x"]),
        st("BADZH=1", &["describe", "skill", "s1", "又一次"]),
        st("-", &["describe", "--todo"]),
        st("-", &["new", "skill", "fresh"]),
        st("-", &["new", "rule", "fresh"]),
        st("-", &["new", "mcp", "fresh"]),
        st("-", &["new", "agent", "fresh"]),
        st("-", &["new", "skill", "fresh"]),
        st("-", &["new", "skill", "s1"]),
        st("-", &["new", "rule", "p1", "--to", "plain"]),
        st("-", &["new", "rule", "p2", "--to", "plain"]),
        st("-", &["new", "rule", "p3", "--to", "nosuch"]),
        st("-", &["new", "rule", "p4", "--to", "src/plain"]),
        st("-", &["new", "rule", "Bad"]),
        st("-", &["new", "rule"]),
        st("-", &["new"]),
        st("-", &["new", "rule", "a", "b"]),
        st("-", &["new", "frob", "a"]),
        st("-", &["new", "rule", "a", "--to"]),
        st("-", &["new", "rule", "a", "--from"]),
        st("-", &["new", "rule", "a", "--force"]),
        st("CD=work/withkit", &["new", "skill", "local"]),
        st("RM=conf/machine.yaml", &["new", "rule", "x"]),
        st("-", &["new", "skill", "sk", "--from", &f_("sk")]),
        st("-", &["new", "skill", "plainsk", "--from", &f_("plainsk"), "--to", "plain"]),
        st("-", &["new", "skill", "nosk", "--from", &f_("files")]),
        st("-", &["new", "rule", "fr", "--from", &f_("files/fr.md")]),
        st("-", &["new", "rule", "fr2", "--from", &f_("files")]),
        st("-", &["new", "mcp", "mm", "--from", &f_("files/mm.txt")]),
        st("-", &["new", "mcp", "mm", "--from", &f_("files")]),
        st("-", &["new", "agent", "ag2", "--from", &f_("files")]),
        st("-", &["new", "rule", "lk", "--from", &f_("files/lk.md")]),
        st("-", &["new", "rule", "nf", "--from", &f_("none")]),
        st("-", &["new", "rule", "url", "--from", "https://example.com/x.git"]),
        st("-", &["new", "rule", "em", "--from"]), // (bash's read -a: the empty field at the end gone)
        st("-", &["new", "mcp", "x", "--config", &tnone]),
        st("-", &["new", "mcp", "--config", &m_("two.json"), "--look"]),
        st("-", &["new", "mcp", "github-server", "--config", &m_("two.json"), "--look"]),
        st("-", &["new", "mcp", "github-server", "--config", &m_("two.json")]),
        st("-", &["new", "mcp", "github-server", "--config", &m_("two.json")]),
        st("-", &["new", "mcp", "github-server", "--config", &m_("two.json"), "--look"]),
        st("-", &["new", "mcp", "web", "--config", &m_("two.json"), "--to", "plain"]),
        st("-", &["new", "mcp", "nope", "--config", &m_("two.json"), "--look"]),
        st("-", &["new", "mcp", "--config", &m_("c1.txt")]),
        st("-", &["new", "mcp", "--config", &m_("c2.txt"), "--look"]),
        st("-", &["new", "mcp", "--config", &m_("c4.toml")]),
        st("-", &["new", "mcp", "--config", &m_("bad.json"), "--look"]),
        st("-", &["new", "mcp", "--config", &m_("empty.txt")]),
        st("-", &["new", "mcp", "Bad", "--config", &m_("c4.toml"), "--look"]),
        st("-", &["new", "mcp", "x", "--config", &m_("c4.toml"), "--to", "nosuch", "--look"]),
        st("-", &["new", "rule", "x", "--config", &m_("c4.toml")]),
        st("KIT_PYPI_URL=http://PyPI.Test/pypi/", &["new", "mcp", "--config", &m_("py.txt"), "--look"]),
        st("KIT_PYPI_URL=http://pypi.test/pypi", &["new", "mcp", "--config", &m_("py2.txt"), "--look"]),
        st("KIT_PYPI_URL=http://pypi.test/pypi;ALLOW=1", &["new", "mcp", "--config", &m_("py.txt"), "--look"]),
        st("KIT_PYPI_URL=http://pypi.test/pypi;ALLOW=2", &["new", "mcp", "--config", &m_("py.txt")]),
        st("-", &["new", "rule", "x", "--look"]),
        st("-", &["new", "rule", "x", "--from", "--look"]),
        st("-", &["new", "mcp", "--look"]),
        st(&hpe, &["files", "--pid", "4242", "--tool", "claude", "--dir", &ptps, "--json"]),
        st(&hpe, &["files", "--pid", "4242", "--tool", "claude", "--dir", &ptps]),
        st(&hpe, &["files", "--pid", "4242", "--tool", "claude", "--dir", &ptps, "--git", "--json"]),
        st(&hpe7, &["files", "--pid", "4242", "--tool", "claude-code", "--dir", &ptps, "--json"]),
        st(&hpe, &["used", "--pid", "4242", "--tool", "claude", "--dir", &ptps, "--json"]),
        st(&hpe, &["used", "--pid", "4242", "--tool", "claude", "--dir", &ptps]),
        st(&hpe, &["files", "--pid", "1", "--tool", "codex", "--dir", &cx, "--json"]),
        st(&hpe, &["files", "--pid", "1", "--tool", "codex", "--dir", &cx]),
        st(&hpe, &["used", "--pid", "1", "--tool", "codex", "--dir", &cx, "--json"]),
        st(&hpe, &["files", "--pid", "1", "--tool", "codex", "--dir", &sub, "--git", "--json"]),
        st(&hpe, &["files", "--pid", "1", "--tool", "claude", "--dir", &tds, "--json"]),
        st(&hpe, &["used", "--pid", "1", "--tool", "claude", "--dir", &tds]),
        st(&hpe, &["files", "--pid", "1", "--tool", "vim", "--dir", &ptps, "--json"]),
        st(&hpe, &["files", "--pid", "1", "--tool", "vim", "--dir", &ptps]),
        st(&hpe, &["files", "--json"]),
        st(&hpe, &["files", "--pid"]),
        st(&hpe, &["files", "--pid", "1", "--what", "--json"]),
        st(&hpe, &["used", "--pid", "x1"]),
        st(&hpe, &["used", "--pid", "1", "--git"]),
        st(&hpe, &["files", "--pid", "1", "--tool", "omp", "--dir", &om, "--json"]),
        st(&hpr, &["files", "--pid", "5555", "--tool", "claude", "--json"]),
        st("KIT_RS_NOW=1796700000", &["outdated"]),
        st("KIT_RS_NOW=1796700000", &["outdated", "--json"]),
        st("KIT_RS_NOW=1796700000", &["outdated", "--json", "--to", "team"]),
        st("KIT_RS_NOW=1796700000", &["outdated", "--to", "plain"]),
        st("KIT_RS_NOW=1796700000", &["outdated", "--to", "plain", "--json"]),
        st("KIT_RS_NOW=1796700000;QUIET=1", &["outdated"]),
        st("CD=work/withkit", &["outdated"]),
        st("RM=conf/machine.yaml;KIT_RS_NOW=1796700000", &["outdated", "--json"]),
        st("RM=conf/machine.yaml", &["outdated"]),
        st("-", &["outdated", "--to"]),
        st("-", &["outdated", "--file", "x"]),
        st("-", &["outdated", "--bogus"]),
        st("-", &["outdated", "--to", "nosuch"]),
        st("-", &["outdated", "--diff", "foo"]),
        st("-", &["outdated", "--diff", "foo", "--json"]),
        st("-", &["outdated", "--diff", "foo", "--file", "SKILL.md"]),
        st("-", &["outdated", "--diff", "foo", "--file", "SKILL.md", "--json"]),
        st("-", &["outdated", "--diff", "whole"]),
        st("-", &["outdated", "--diff", "whole", "--json"]),
        st("-", &["outdated", "--diff", "whole", "--file", "notes.txt", "--json"]),
        st("-", &["outdated", "--diff", "tagged", "--json"]),
        st("-", &["outdated", "--diff", "bar"]),
        st("-", &["outdated", "--diff", "last", "--json"]),
        st("QUIET=1", &["outdated", "--diff", "foo"]),
        st("CD=work/withkit", &["outdated", "--diff", "foo"]),
        st("-", &["outdated", "--diff", "x", "--to", "plain"]),
        st("-", &["outdated", "--diff", "foo", "--to", "plain", "--json"]),
        st("-", &["outdated", "--diff", "foo", "--to", "nosuch", "--json"]),
        st("-", &["outdated", "--diff", "nosuch"]),
        st("RM=conf/machine.yaml", &["outdated", "--diff", "foo", "--json"]),
        st("-", &["outdated", "--diff", "na", "--json"]),
        st("-", &["outdated", "--diff", "evil"]),
        st("-", &["outdated", "--diff", "gone", "--json"]),
        st("-", &["outdated", "--diff", "baz"]),
        st("-", &["outdated", "--diff", "foo", "--file", "../x", "--json"]),
        st("-", &["outdated", "--diff", "foo", "--file"]),
        st("-", &["list"]),
        st("RM=conf/machine.yaml", &["list"]),
        st("-", &["tools"]),
        st("KIT_OS=mac", &["tools"]),
        st("KIT_OS=windows", &["tools"]),
        st("RM=conf/machine.yaml", &["tools"]),
        st("NUL=1", &["tools"]),
        st("KIT_RS_NOW=1800000000", &["list", "--json"]),
        st("KIT_RS_NOW=1800000000;GITHUB_TOKEN=tok", &["list", "--json"]),
        st("KIT_RS_NOW=1800000000;GSRC=1", &["list", "--json"]),
        st("KIT_RS_NOW=1800000000", &["list", "--json", "--fields", "summary,items.name,items.version"]),
        st("KIT_RS_NOW=1800000000;BLK=1;SIGN=1;VERS=1", &["list", "--json"]),
        st("KIT_RS_NOW=1800000600", &["list", "--json", "--tool", "claude"]),
        st("KIT_RS_NOW=1800003000", &["list", "--json"]),
        st("KIT_RS_NOW=1800000000;RM=conf/machine.yaml", &["list", "--json"]),
        st("-", &["list", "--json", "--bogus"]),
        st("KIT_RS_NOW=1800000000;HERE=1", &["list", "--json", "--dir", &ptps]),
        st("KIT_RS_NOW=1800000000", &["list", "--json", "--dir", &nothere, "--fields", "here,summary"]),
        st(&hpc, &["list", "--json", "--pid", "999999999", "--tool", "claude", "--dir", &ptps]),
        st(&hpu, &["list", "--json", "--pid", &pidv, "--tool", "codex", "--dir", &cx]),
        st(&hpn, &["list", "--json", "--pid", "999999999", "--tool", "other", "--fields", "items.name,items.loaded,here"]),
        st(&hpn, &["list", "--json", "--pid", "999999999", "--tool", "pi"]),
        st("-", &["outdated", "--diff", "12"]),
    ];
    let outd = kit_rs::list::cksum(format!("file://{pp}/up").as_bytes()).0.to_string();
    gd.subs.push(("OUTD".into(), outd));
    gd.subs.push(("PDN".into(), pdn.clone()));
    let gen = Gen { t_dir: td.clone(), p: p.clone(), sr: sr.clone(), f: f.clone(), fb: fb.clone(), tfb, kit: t.repo().join("unix/kit"), pid, sid: SID, ptp: ptp.clone(), pd_name: pdn, home: t.home() };
    let mut nd = 0;
    for (i, (e, a)) in steps.iter().enumerate() {
        let i = i + 1;
        let g0 = gen.gt(&gd, &sr);
        let ra = gd.next("side");
        let k0 = rds(&rs_exit).lines().count();
        let (o, er, c) = gen.runk(t, e, a);
        let sr_r = td.join("s.r");
        let mut rb = o;
        rb.extend(b"\n@@err\n");
        rb.extend(er);
        rb.extend(format!("\n@@rc {c}\n@@state\n").into_bytes());
        rb.extend(diff_full(t, g0.trim_end_matches('\n').to_string() + "\n", gen.gt(&gd, &sr_r)));
        let st_s = format!("{e}|{}", a.join("|"));
        let tail: Vec<String> = rds(&rs_exit).lines().skip(k0).map(String::from).collect();
        let mine = tail.iter().any(|l| {
            let mut it = l.splitn(3, ' ');
            let (n, c1) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && c1 == a[0]
        });
        if !mine {
            t.say(&format!("  step {i} ({st_s}): not kit-rs's"));
        }
        let (ra, rb) = (trim_nl(&ra), trim_nl(&rb));
        if ra != rb {
            nd += 1;
            t.say(&format!("  step {i} differs ({st_s}): bash | kit-rs\n{}", diff(t, &[ra, b"\n"].concat(), &[rb, b"\n"].concat())));
        }
        // (not left for the next steps)
        for x in e.split(';') {
            let (k, v) = x.split_once('=').unwrap_or((x, ""));
            match k {
                "RM" | "PUT" => {
                    let _ = std::fs::copy(sr.join(v), sr_r.join(v));
                    copy_times(&sr.join(v), &sr_r.join(v));
                }
                "BADRULE" => {
                    let _ = std::fs::remove_file(sr_r.join("src/team/rules/latin1.md"));
                }
                "ROSTER" => rm_rf(&sr_r.join("home/.claude/daemon")),
                "ALLOW" => {
                    let _ = std::fs::copy(sr.join("src/team/kit.yaml"), sr_r.join("src/team/kit.yaml"));
                    copy_times(&sr.join("src/team/kit.yaml"), &sr_r.join("src/team/kit.yaml"));
                }
                "NUL" => {
                    let _ = std::fs::remove_file(sr_r.join("src/team/tools/nulv.yaml"));
                }
                _ => {}
            }
        }
        let _ = std::fs::remove_file(fb.join("nulv"));
        rm_rf(&sr);
        let _ = std::fs::rename(&sr_r, &sr);
    }
    let n = steps.len();
    let ex = rds(&rs_exit);
    let nb = ex.lines().filter(|l| l.split(' ').next() == Some("3")).count();
    t.say(&format!("kit-rs describe, new, tools, files, used, outdated, list: {n} steps against bash, {nd} differ; kit-rs said 3 to {nb}"));
    t.check(&format!("kit describe, new, tools, files, used, outdated, list: kit-rs the bytes bash leaves (out, err, exit, the state; {n} steps, {nd} differ)"), nd == 0, &[&nd.to_string()]);
    let ours = ex
        .lines()
        .filter(|l| {
            let mut it = l.splitn(3, ' ');
            let (c0, c1) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            !c0.is_empty() && c0.bytes().all(|b| b.is_ascii_digit()) && ["describe", "new", "tools", "files", "used", "outdated", "list"].contains(&c1)
        })
        .count();
    t.check(
        "kit-rs did them itself (but files of omp, a Claude the daemon knows, list --json not set up, with words bash says no to, or the --pid of an omp, outdated --diff of a name awk takes for a number)",
        nb == 6 && ours == n,
        &[&ex],
    );
    let dz = rds(sr.join("src/team/descriptions-zh.txt"));
    let dz_t = dz.trim_end_matches('\n');
    let mut sorted: Vec<&str> = dz_t.lines().collect();
    sorted.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    t.check(
        "kit describe by kit-rs: written for this very description, sorted, the others kept",
        dz.lines().any(|l| l.strip_prefix("skill:s1\t").and_then(|r| r.strip_suffix("\t又一次")).is_some_and(|h| h.len() == 12 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))))
            && dz.lines().any(|l| l == "rule:x\ty")
            && sorted.join("\n") == dz_t,
        &[&dz],
    );
    let stt = rds(sr.join("conf/state.tsv"));
    let from = format!("from\tskill:sk@{pp}/src/team\t");
    t.check(
        "kit new --from by kit-rs: a skill's .md and (named in it) scripts/, not LICENSE, README, .git, links, caches; its hash in state.tsv",
        sr.join("src/team/skills/sk/ref/more.md").is_file()
            && sr.join("src/team/skills/sk/scripts/go.sh").is_file()
            && !sr.join("src/team/skills/sk/LICENSE").exists()
            && std::fs::symlink_metadata(sr.join("src/team/skills/sk/linked.md")).is_err()
            && !sr.join("src/team/skills/sk/scripts/__pycache__").exists()
            && !sr.join("src/plain/skills/plainsk/scripts").exists()
            && stt.lines().any(|l| l.strip_prefix(&from).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))),
        &[&stt],
    );
    t.check(
        "kit new by kit-rs: the skeletons where kit.yaml is, in the first source, in --to's",
        sr.join("src/team/skills/fresh/SKILL.md").is_file()
            && sr.join("src/plain/rules/p2.md").is_file()
            && sr.join("work/withkit/skills/local/SKILL.md").is_file()
            && rds(sr.join("src/team/mcp/fresh.yaml")).lines().any(|l| l.starts_with("description: （這個 MCP 做什麼")),
        &[],
    );
    // (bash's side read from the gold: kit-rs's two only)
    let cl = rds(td.join("curl.log"));
    t.check(
        "kit new mcp --config by kit-rs, a pip package: PyPI asked at KIT_PYPI_URL (its host lower case), not when allowed_hosts leaves it out",
        cl.lines().filter(|l| l.contains("pysrv/json")).count() == 2 && cl.lines().any(|l| l == "-fsSL --max-time 20 http://PyPI.Test/pypi/pysrv/json") && cl.contains("nopkg/json"),
        &[&cl],
    );
    rm_rf(&p);
    cp_r(&sr, &p);
    for e in std::fs::read_dir(p.join("conf/cache")).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("list-") {
            rm_rf(&e.path());
        }
    }
    let kr = |home: Option<&Path>, args: &[&str], extra: &[(&str, &str)]| -> String {
        let mut c = cmd(t, &gen.kit);
        if let Some(h) = home {
            c.env("HOME", h);
        }
        c.env("KIT_PROBE_WAIT", "30").env("AGENTKIT_CONFIG", p.join("conf")).env("PATH", path_with(t, &[&f, &fb])).env("KIT_RS", f.join("kit-rs")).envs(extra.iter().copied()).args(args).current_dir(&td);
        let r = run_in(c, &td.join(".o"));
        // (2>&1: what each wrote, stdout then stderr; $(…): the new lines at the end gone)
        let mut o = String::from_utf8_lossy(&[r.out, r.err].concat()).into_owned();
        while o.ends_with('\n') {
            o.pop();
        }
        o
    };
    kr(None, &["list", "--json"], &[("KIT_RS_NOW", "1800000000")]);
    let mut ws: Vec<String> = std::fs::read_dir(p.join("conf/cache")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("list-") && n.ends_with(".json.watch")).collect();
    ws.sort();
    let wf = ws.first().map(|n| p.join("conf/cache").join(n));
    let wt = wf.as_ref().map(rds).unwrap_or_default();
    let kept = wf.as_ref().map(|x| PathBuf::from(s(x).trim_end_matches(".watch").to_string()));
    let first = wt.lines().next().unwrap_or("");
    let two_nums = first.split_once(' ').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit()));
    t.check(
        "kit list --json by kit-rs: kept in conf/cache with what it read (.watch: the files' cksum, the sources and their git, PATH)",
        wf.is_some()
            && kept.as_ref().is_some_and(|k| std::fs::metadata(k).is_ok_and(|m| m.len() > 0))
            && two_nums
            && wt.lines().any(|l| l == format!("r {pp}/src/gsrc/.git/HEAD"))
            && wt.lines().any(|l| l.starts_with("0 /"))
            && !kept.as_ref().is_some_and(|k| PathBuf::from(format!("{}.lock", s(k))).exists()),
        &[&wt],
    );
    // kit files, kit used by kit-rs (the steps above: the same as bash): what they say
    rm_rf(&p);
    cp_r(&sr, &p);
    let xo = kr(Some(&hp), &["files", "--pid", "4242", "--tool", "claude", "--dir", &ptps, "--json"], &[]);
    let yo = kr(Some(&hp), &["used", "--pid", "4242", "--tool", "claude", "--dir", &ptps, "--json"], &[]);
    let zo = kr(Some(&hp), &["files", "--pid", "1", "--tool", "codex", "--dir", &cx, "--json"], &[]);
    t.check(
        "kit files by kit-rs: turns newest first (a sub-agent's in the turn it ran in, one without files left out), their words cut at 30 (a low surrogate not counted)",
        xo.contains("\"turns\": [{\"n\": 4, \"at\": \"2026-11-13T04:00:00Z\", \"text\": \"line1 line2 end \\u00e9\\ud83d\\ude00 第一第二第三第四第五第…\"") && xo.contains("{\"n\": 2, \"at\": \"2026-11-12T18:00:00Z\", \"text\": \"hc home/t1p：一二三四五六七八九十一二三四五六七八…\""),
        &[&xo],
    );
    t.check(
        "kit used by kit-rs: a plugin's skill, MCP servers (plugin_kit-mcp off)",
        yo.contains("{\"name\": \"pt-review\", \"plugin\": \"pt\", \"count\": 1, \"turn\": 1}") && yo.contains("{\"name\": \"srv\", \"count\": 1, \"turn\": 3}") && yo.contains("{\"name\": \"two\","),
        &[&yo],
    );
    t.check(
        "kit files (codex) by kit-rs: patches, FileChange items, patch_apply events",
        zo.contains(&format!("{ptps}/cx/m.txt")) && zo.contains(&format!("{ptps}/cx/p.txt")) && zo.contains(&format!("\"path\": \"{ptps}/cx/new.txt\", \"tag\": \"write\"")),
        &[&zo],
    );
    let wo = kr(None, &["outdated"], &[]);
    let oj = kr(None, &["outdated", "--json"], &[]);
    let st_ = |p: &str| wo.lines().any(|l| l.starts_with(p));
    t.check(
        "kit outdated by kit-rs: new, changed elsewhere, a tag, gone (its .git off: allowed), not in collect_sources; the last line with no new line not read",
        st_("  foo：有新版本 ")
            && st_("  bar：最新（原作者改的是 repo 裡別的地方")
            && st_("kit: baz：連不到 ")
            && st_("  tagged：最新（")
            && st_("  whole：有新版本")
            && st_("kit: gone：連不到 ")
            && wo.contains("kit: na：example.com/x/y 已經不在 collect_sources")
            && !wo.contains("last")
            && oj.contains("\"name\": \"na\", \"url\": \"https://example.com/x/y\", \"path\": \"x\", \"ref\": \"\", \"commit\": \"abc\", \"now\": \"\", \"state\": \"skipped\""),
        &[&wo, &oj],
    );
    t.check(
        "kit outdated by kit-rs: a lock commit starting with - (git would take it as an option): not asked, said; --json: skipped",
        wo.contains("kit: evil：third_party.lock 的網址或 commit 不能用") && oj.lines().any(|l| l.find("\"name\": \"evil\"").is_some_and(|i| l[i..].contains("\"state\": \"skipped\""))) && !p.join("pwned-o").exists(),
        &[&wo, &oj],
    );
    rm_rf(&p);
    rm_rf(&sr);
}

/// B without the new lines at its end ($(…))
fn trim_nl(b: &[u8]) -> &[u8] {
    let mut n = b.len();
    while n > 0 && b[n - 1] == b'\n' {
        n -= 1;
    }
    &b[..n]
}
/// diff A B's whole output (the state before and after a step)
fn diff_full(t: &Ctx, a: String, b: String) -> Vec<u8> {
    let d = t.dir().join(".dfull");
    mkdir(&d);
    w(d.join("a"), a);
    w(d.join("b"), b);
    let mut c = std::process::Command::new("diff");
    c.arg(d.join("a")).arg(d.join("b"));
    let o = c.output().map(|o| o.stdout).unwrap_or_default();
    rm_rf(&d);
    o
}
/// cp -p's times (FROM's modified time on TO)
fn copy_times(from: &Path, to: &Path) {
    if let Ok(m) = std::fs::metadata(from).and_then(|m| m.modified()) {
        if let Ok(f) = std::fs::File::options().write(true).open(to) {
            let _ = f.set_modified(m);
        }
    }
}
}
