//! kit uninstall by kit-rs (tests/sh/rs-uni.sh; #291, rs/src/uninstall.rs) against what bash did, kept in tests/gold/rs-uni
//! (lib.sh's gold, #357). Each case is set up once (kit init and kit add as a user would; then what the case needs), copied, and
//! kit uninstall run: stdout, stderr, exit code, what it asked of claude, codex and omp (fake ones, logged), and every file left
//! in HOME (its type, mode, cksum, a link's target; the main ones in full) compared. The user's own must be what is left. What
//! bash read its own way: said, nothing taken out. Last, unix/kit's own part: kit-rs dead holding kit's lock.
use crate::ctx::Ctx;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

struct U<'a> {
    c: &'a Ctx,
    p: PathBuf,
    tpl: PathBuf,
    h: PathBuf,
    cf: PathBuf,
    fb: PathBuf,
    fall: PathBuf,
    kd: String,
    /// KIT_LOCK_WAIT of the case
    lw: std::cell::Cell<u32>,
}

type Setup = fn(&U);

impl U<'_> {
    fn path(&self) -> String {
        format!("PATH={}:{}:{}:{}", s(&self.fb), s(&self.c.bin()), s(&self.c.fakes()), std::env::var("PATH").unwrap_or_default())
    }
    /// kit as the user runs it in the case's folder (unix/kit, kit-rs its), the fake tools first
    fn kh(&self, args: &[&str]) {
        let mut a = vec![s(&self.c.kit_sh())];
        a.extend(args.iter().map(|x| x.to_string()));
        let n = self.p.join(".kh");
        let env = [format!("HOME={}", s(&self.h)), self.path(), format!("KIT_RS={}", s(&self.c.kit_rs()))];
        run_in(self.c, &self.p, &env, &a, None, &n, &n);
        let _ = std::fs::remove_file(n);
    }
    fn sk(&self, d: &Path) {
        let n = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.c.w(&d.join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
    }
    fn app(&self, f: &Path, t: &[u8]) {
        let mut b = bytes(f);
        b.extend_from_slice(t);
        self.c.w(f, b);
    }
    /// pset FILE: python's json.load, the change, json.dump(indent=2) (kit_rs::json writes the same layout; ASCII only, no new
    /// line at the end, as json.dump)
    fn pset(&self, f: &Path, ops: &str) {
        let mut d = match kit_rs::json::Doc::parse(&bytes(f)) {
            Ok(d) => d,
            Err(e) => panic!("pset {}: {e}", f.display()),
        };
        d.apply_ops(ops.as_bytes(), b"").unwrap_or_else(|e| panic!("pset {}: {e}", f.display()));
        let b = d.to_bytes();
        let t = String::from_utf8_lossy(&b);
        let t = t.strip_suffix('\n').unwrap_or(&t);
        let mut o = String::new();
        for ch in t.chars() {
            if ch.is_ascii() {
                o.push(ch);
            } else {
                let mut u = [0u16; 2];
                for x in ch.encode_utf16(&mut u) {
                    o += &format!("\\u{x:04x}");
                }
            }
        }
        self.c.w(f, o);
    }
    // base: fake claude (an old one: kit's MCP in ~/.claude.json), codex and omp that log what they are asked (a line of P/fail
    // that is the same: it fails, its words on both streams); the user's own files; kit init, a skill and an MCP added
    fn base(&self) {
        let (c, h, p) = (self.c, &self.h, s(&self.p));
        for d in [&self.fb, &h.join(".codex"), &h.join(".omp/agent"), &h.join(".claude")] {
            let _ = std::fs::create_dir_all(d);
        }
        for t in ["claude", "codex", "omp"] {
            let f = self.fb.join(t);
            c.w(&f, format!("#!/bin/sh\ncase \"$1\" in --version) echo \"1.0.0 (x)\"; exit 0;; app-server) exit 0;; esac\necho \"{t} $*\" >> \"{p}/tools.log\"\nif [ -f \"{p}/fail\" ] && grep -qxF \"{t} $*\" \"{p}/fail\"; then echo \"boom one\"; echo \"boom two\" >&2; exit 1; fi\nexit 0\n"));
            chmod(&f, 0o755);
        }
        self.sk(&h.join(".claude/skills/my-own"));
        self.sk(&h.join(".claude/skills/npxed"));
        self.sk(&h.join(".agents/skills/mine"));
        c.w(&h.join(".claude/CLAUDE.md"), "# My notes\nBe brief.\n");
        c.w(&h.join(".claude/settings.json"), "{\n  \"model\": \"opus\",\n  \"permissions\": {\n    \"deny\": [\n      \"Bash(rm -rf:*)\"\n    ]\n  },\n  \"hooks\": {\n    \"SessionStart\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"my-hook\"\n          }\n        ]\n      }\n    ]\n  }\n}\n");
        c.w(&h.join(".claude.json"), "{\n  \"numStartups\": 5,\n  \"mcpServers\": {\n    \"selfmcp\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
        c.w(&h.join(".codex/config.toml"), "model = \"o3\"\n\n[mcp_servers.cxmine]\ncommand = \"mine\"\n");
        c.w(&h.join(".codex/AGENTS.md"), "# my codex notes\n");
        c.w(&h.join(".omp/agent/AGENTS.md"), "# my omp notes\n");
        c.w(&h.join(".omp/agent/mcp.json"), "{\n  \"mcpServers\": {\n    \"ompmine\": {\n      \"command\": \"y\"\n    }\n  }\n}\n");
        c.w(&h.join(".omp/agent/config.yml"), "theme: dark\ncompaction:\n  thresholdPercent: 80\n");
        self.kh(&["init", &c.team()]);
        self.kh(&["add", "skill", "gerrit-review"]);
        self.kh(&["add", "mcp", "gerrit"]);
    }
    /// the dump of what a run left (nt: this run's folder, kit's folder, times made the same)
    fn dump(&self, rc: i32) -> Vec<u8> {
        let (p, h) = (&self.p, &self.h);
        let mut o = format!("== rc {rc}\n== stdout\n").into_bytes();
        o.extend(bytes(&p.join("o")));
        o.extend(b"== stderr\n");
        o.extend(bytes(&p.join("e")));
        o.extend(b"== tools\n");
        o.extend(bytes(&p.join("tools.log")));
        o.extend(b"== files\n");
        let mut fs: Vec<String> = vec![];
        for top in ["home", "dots", "proj", "proj2"] {
            fs.extend(find(&p.join(top)).into_iter().map(|x| if x == "." { top.to_string() } else { format!("{top}/{}", &x[2..]) }));
        }
        fs.sort();
        for f in fs {
            let q = p.join(&f);
            let m = std::fs::symlink_metadata(&q);
            let l = if m.as_ref().is_ok_and(|m| m.file_type().is_symlink()) {
                format!("L {f} -> {}", std::fs::read_link(&q).map(|x| s(&x)).unwrap_or_default())
            } else if q.is_dir() {
                format!("D {f} {}", mode(&q))
            } else {
                format!("F {f} {} {}", mode(&q), cksum(&self.nt(&bytes(&q))))
            };
            o.extend(fix(&l).into_bytes());
            o.push(b'\n');
        }
        for f in [".claude/CLAUDE.md", ".claude/settings.json", ".claude.json", ".codex/config.toml", ".codex/AGENTS.md", ".codex/hooks.json", ".omp/agent/AGENTS.md", ".omp/agent/mcp.json", ".omp/agent/config.yml", ".config/agentkit/state.tsv", ".config/agentkit/dirs", ".config/agentkit/blocked.tsv"] {
            if h.join(f).exists() {
                o.extend(format!("-- {f}\n").into_bytes());
                o.extend(self.nt(&bytes(&h.join(f))));
                o.push(b'\n');
            }
        }
        o
    }
    /// sed -E -e "s#$T#T#g" -e "s#$KD#KIT#g" -e 's/(^|[^0-9])1[78][0-9]{8}([^0-9]|$)/\1NOW\2/g'
    fn nt(&self, b: &[u8]) -> Vec<u8> {
        let b = replace(b, s(&self.c.dir()).as_bytes(), b"T");
        let b = replace(&b, self.kd.as_bytes(), b"KIT");
        let mut o = Vec::with_capacity(b.len());
        for l in b.split_inclusive(|&c| c == b'\n') {
            let (body, nl) = match l.last() {
                Some(b'\n') => (&l[..l.len() - 1], &l[l.len() - 1..]),
                _ => (l, &l[..0]),
            };
            let n = body.len();
            let num = |i: usize| i + 10 <= n && (body[i] == b'1') && (body[i + 1] == b'7' || body[i + 1] == b'8') && body[i + 2..i + 10].iter().all(u8::is_ascii_digit);
            let tail = |i: usize| i == n || !body[i].is_ascii_digit();
            let mut i = 0;
            while i < n {
                // (^|[^0-9]) then the number then ([^0-9]|$), the leftmost match first
                if i == 0 && num(0) && tail(10) {
                    o.extend_from_slice(b"NOW");
                    if 10 < n {
                        o.push(body[10]);
                    }
                    i = (11).min(n);
                    continue;
                }
                if !body[i].is_ascii_digit() && num(i + 1) && tail(i + 11) {
                    o.push(body[i]);
                    o.extend_from_slice(b"NOW");
                    if i + 11 < n {
                        o.push(body[i + 11]);
                    }
                    i = (i + 12).min(n);
                    continue;
                }
                o.push(body[i]);
                i += 1;
            }
            o.extend_from_slice(nl);
        }
        o
    }
    fn side(&self, setup_name: &str, args: &[&str]) -> (i32, Vec<u8>) {
        rm_rf(&self.p);
        cp_r(&self.tpl, &self.p);
        let codex = self.h.join(".codex");
        if setup_name == "odd_ro" {
            chmod(&codex, 0o555);
        }
        let mut a = vec![s(&self.c.kit_rs()), "uninstall".into()];
        a.extend(args.iter().map(|x| x.to_string()));
        let env = [format!("HOME={}", s(&self.h)), format!("KIT_RS_LOG={}", s(&self.fall)), format!("KIT_LOCK_WAIT={}", self.lw.get()), self.path()];
        let rc = run_in(self.c, &self.p, &env, &a, None, &self.p.join("o"), &self.p.join("e"));
        chmod_u(&codex, 0o200);
        (rc, self.dump(rc))
    }
}

/// dump's sed: state.tsv's mode, a pending question's line, a temp file's name
fn fix(l: &str) -> String {
    if let Some(r) = l.strip_prefix("F home/.config/agentkit/state.tsv ") {
        if r.len() >= 10 && r[..10].bytes().all(|c| b"-rwx".contains(&c)) {
            return format!("F home/.config/agentkit/state.tsv (mode){}", &r[10..]);
        }
    }
    if let Some(r) = l.strip_prefix("F home/.config/agentkit/notes/pending/") {
        if let Some(i) = r.find(' ') {
            return format!("F home/.config/agentkit/notes/pending/{} (made by the setup: its time)", &r[..i]);
        }
    }
    let mut o = l.to_string();
    for ext in [".tsv.", ".json.", ".toml."] {
        if let Some(i) = o.find(ext) {
            let j = i + ext.len();
            let b = o.as_bytes();
            if j + 7 <= b.len() && b[j..j + 6].iter().all(u8::is_ascii_alphanumeric) && b[j + 6] == b' ' {
                o.replace_range(j..j + 6, "XXXXXX");
            }
        }
    }
    o
}

fn full(u: &U) {
    u.base();
    more(u);
}
// more: plugins of kit's (each tool has demo; kit's MCP plugin for Claude installed), the team's compact in Claude and omp
fn more(u: &U) {
    let (c, cf, h) = (u.c, &u.cf, &u.h);
    c.w(&cf.join("plugins/demo/.claude-plugin/plugin.json"), "{\"name\":\"demo\"}\n");
    c.w(&cf.join("plugins/kit-mcp/.claude-plugin/plugin.json"), "{\"name\":\"kit-mcp\"}\n");
    c.w(&h.join(".claude/plugins/installed_plugins.json"), "{\"plugins\": {\"kit-mcp@kit\": [{}], \"demo@kit\": [{}]}}\n");
    u.app(&cf.join("state.tsv"), b"plugin\tdemo\t123\nplugin.claude\tdemo\t123\nplugin.codex\tdemo\t123\nplugin.omp\tdemo\t123\nmcp.claude\tgerrit\tkit-mcp\ncompact\tclaude\t80\ncompact\tomp\t80\n");
    u.pset(&h.join(".claude/settings.json"), "set\tenv.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE\t\"80\"\nset\tenv.MINE\t\"1\"\n");
}
fn self_(u: &U) {
    full(u);
    u.c.w(&u.h.join(".local/bin/kit"), "kit\n");
    u.c.w(&u.h.join(".local/share/agentkit/kit"), "x\n");
}
fn bare(u: &U) {
    let _ = std::fs::create_dir_all(&u.h);
}
fn noend(u: &U) {
    full(u);
    u.app(&u.h.join(".claude/CLAUDE.md"), b"\n<!-- agentkit:begin (managed by kit, do not edit) -->\nstray\n");
}
fn tomlnoend(u: &U) {
    full(u);
    let f = u.h.join(".codex/config.toml");
    let mut b = b"# agentkit:top:begin (managed by kit, do not edit)\nx = 1\n".to_vec();
    b.extend(bytes(&f));
    u.c.w(&f, b);
}
fn keep(u: &U) {
    full(u);
    let _ = std::fs::remove_file(u.cf.join("codex-block.toml"));
    let f = u.h.join(".codex/config.toml");
    let t = u.c.read(&f).replacen("# agentkit:end\n", "[projects.\"/x\"]\ntrust_level = \"trusted\"\n\n# agentkit:end\n", 1);
    u.c.w(&f, t);
}
fn ownstatus(u: &U) {
    full(u);
    u.pset(&u.h.join(".claude/settings.json"), "set\tstatusLine\t{\"type\": \"command\", \"command\": \"mine\"}\n");
}
fn toolfail(u: &U) {
    full(u);
    u.c.w(&u.p.join("fail"), "claude plugin uninstall demo@kit --scope user\nomp config reset compaction.thresholdPercent\n");
}
fn gonedir(u: &U) {
    full(u);
    let p = s(&u.p);
    u.c.w(&u.cf.join("dirs"), format!("{p}/gone\n\n{p}/gone2\n  \n{p}/gone\n"));
}
fn gonedir1(u: &U) {
    full(u);
    u.c.w(&u.cf.join("dirs"), format!("{}/gone\n", s(&u.p)));
}
fn crlf(u: &U) {
    full(u);
    let f = u.h.join(".claude/CLAUDE.md");
    u.c.w(&f, replace(&bytes(&f), b"\n", b"\r\n"));
}
fn link(u: &U) {
    full(u);
    let _ = std::fs::create_dir_all(u.p.join("dots"));
    let _ = std::fs::rename(u.h.join(".claude/CLAUDE.md"), u.p.join("dots/CLAUDE.md"));
    ln_s(u.p.join("dots/CLAUDE.md"), &u.h.join(".claude/CLAUDE.md"));
}
fn onlykit(u: &U) {
    full(u);
    u.c.w(&u.h.join(".omp/agent/AGENTS.md"), "<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n<!-- agentkit:end -->\n");
}
fn busy(u: &U) {
    full(u);
    let _ = std::fs::create_dir(u.cf.join("sync.lock"));
    u.lw.set(0);
}
fn wait3(u: &U) {
    full(u);
    let _ = std::fs::create_dir(u.cf.join("sync.lock"));
    u.lw.set(3);
}
// folders with their own (kit add --dir): one kit put a rule and a skill in (a CLAUDE.md of the user's there); one whose .claude
// is a link out of it (left as it is, its line kept)
fn folder(u: &U) {
    full(u);
    let _ = std::fs::create_dir_all(u.p.join("proj2"));
    u.c.w(&u.p.join("proj/CLAUDE.md"), "# proj notes\n");
    let (pj, pj2) = (s(&u.p.join("proj")), s(&u.p.join("proj2")));
    u.kh(&["add", "--dir", &pj, "rule", "security"]);
    u.kh(&["add", "--dir", &pj, "skill", "gerrit-review"]);
    u.kh(&["add", "--dir", &pj2, "rule", "security"]);
}
fn folderlink(u: &U) {
    folder(u);
    let _ = std::fs::create_dir(u.p.join("dots"));
    rm_rf(&u.p.join("proj2/.claude"));
    ln_s(u.p.join("dots"), &u.p.join("proj2/.claude"));
}
// what it cannot read or write: said, before anything
fn odd_dir(u: &U) {
    full(u);
    u.c.w(&u.p.join("proj/.agentkit"), "rule:security\n");
    u.c.w(&u.cf.join("dirs"), format!("{}/proj\n", s(&u.p)));
}
fn odd_json(u: &U) {
    full(u);
    u.c.w(&u.h.join(".claude/settings.json"), "{\"model\": \n");
}
fn odd_glob(u: &U) {
    full(u);
    u.app(&u.cf.join("state.tsv"), b"skill\ta*\t1\n");
}
fn odd_yaml(u: &U) {
    full(u);
    u.c.w(&u.h.join(".omp/agent/config.yml"), "compaction: [x\n");
}
fn odd_blocked(u: &U) {
    full(u);
    let h = s(&u.h);
    u.app(&u.cf.join("blocked.tsv"), format!("claude\tskill\tz\tfolder\t{h}\t{h}/z\t{h}/bad.json\tnone\n").as_bytes());
    u.c.w(&u.h.join("bad.json"), "{x\n");
}
fn odd_nul(u: &U) {
    full(u);
    u.app(&u.cf.join("state.tsv"), b"told\tx\0y\t1\n");
}
// (no plugins, nothing blocked: kit-rs's sync-plugins and sync-blocks say nothing on a config.toml they cannot write)
fn odd_ro(u: &U) {
    u.base();
    let _ = std::fs::remove_file(u.cf.join("blocked.tsv"));
    chmod(&u.h.join(".codex"), 0o555);
}
fn odd_mcpjson(u: &U) {
    full(u);
    u.c.w(&u.h.join(".claude.json"), "not json\n");
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("kit uninstall by kit-rs against bash's kept output: Linux's and macOS'");
    }
    umask022();
    let mut g = Gold::new(c, "rs-uni");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-uni");
    }
    let t = c.dir();
    let p = t.join("un");
    let h = p.join("home");
    let u = U { c, tpl: t.join("untpl"), cf: h.join(".config/agentkit"), fb: p.join("bin"), h, fall: t.join("un.fall"), kd: s(&c.repo()), lw: std::cell::Cell::new(60), p };
    c.w(&u.fall, "");
    let root = c.run("id", &["-u"]).text() == "0";
    let mut cases: Vec<(&str, &str, Setup, Vec<&str>)> = vec![];
    for (n, f) in [
        ("full", full as Setup),
        ("bare", bare),
        ("noend", noend),
        ("tomlnoend", tomlnoend),
        ("keep", keep),
        ("ownstatus", ownstatus),
        ("toolfail", toolfail),
        ("gonedir", gonedir),
        ("gonedir1", gonedir1),
        ("crlf", crlf),
        ("link", link),
        ("onlykit", onlykit),
        ("busy", busy),
        ("wait3", wait3),
        ("folder", folder),
        ("folderlink", folderlink),
        ("odd_dir", odd_dir),
        ("odd_json", odd_json),
        ("odd_glob", odd_glob),
        ("odd_yaml", odd_yaml),
        ("odd_blocked", odd_blocked),
        ("odd_nul", odd_nul),
        ("odd_mcpjson", odd_mcpjson),
    ] {
        cases.push((n, n, f, vec![]));
    }
    cases.push(("self", "self_", self_, vec!["--self"]));
    cases.push(("notself", "self_", self_, vec!["x", "--self"]));
    if !root {
        cases.push(("odd_ro", "odd_ro", odd_ro, vec![]));
    }
    let mut rs: HashMap<&str, String> = HashMap::new();
    let (mut bad, mut n_case) = (String::new(), 0);
    for (name, sname, setup, args) in &cases {
        rm_rf(&u.p);
        rm_rf(&u.tpl);
        let _ = std::fs::create_dir_all(&u.p);
        u.lw.set(60);
        setup(&u);
        c.w(&u.p.join("tools.log"), "");
        chmod_u(&u.h.join(".codex"), 0o200);
        cp_r(&u.p, &u.tpl);
        let want = g.next("case");
        let (_, got) = u.side(sname, args);
        g.got(&got);
        n_case += 1;
        if want != got {
            bad += &format!(" {name}");
            c.say(&format!("  {name}:\n{}", first_diff(&want, &got)));
        }
        rs.insert(name, String::from_utf8_lossy(&got).into_owned());
    }
    c.check(&format!("kit uninstall: kit-rs the same as bash in all {n_case} cases (words, exit code, the tools asked, every file left)"), bad.is_empty(), &[&bad]);
    let ur = |n: &str| rs.get(n).cloned().unwrap_or_default();
    // tx CASE FILE : that file's text as kit-rs left it
    let tx = |n: &str, f: &str| {
        let x = ur(n);
        let mut on = false;
        let mut o = vec![];
        for l in x.lines() {
            if l == format!("-- {f}") {
                on = true;
                continue;
            }
            if l.starts_with("-- ") {
                on = false;
            }
            if on {
                o.push(l.to_string());
            }
        }
        o.join("\n").trim_end_matches('\n').to_string()
    };
    let tools = |n: &str| ur(n).lines().skip_while(|l| *l != "== tools").take_while(|l| *l != "== files").skip(1).map(String::from).collect::<Vec<_>>();
    let has_l = |x: &str, l: &str| x.lines().any(|y| y == l);
    let rc_is = |x: &str, n: i32| has_l(x, &format!("== rc {n}"));
    let starts = |x: &str, p: &str| x.lines().any(|y| y.starts_with(p));
    let f = ur("full");
    let st = tx("full", ".claude/settings.json");
    c.check(
        "kit uninstall by kit-rs: your own files stay as they were, kit's gone (blocks, skills, MCP, hooks, deny, statusLine, compact, state)",
        rc_is(&f, 0)
            && has_l(&f, "kit：已移除 kit 放進 Claude、Codex、omp 的東西（你自己的檔案沒動）")
            && tx("full", ".claude/CLAUDE.md") == "# My notes\nBe brief."
            && tx("full", ".codex/AGENTS.md") == "# my codex notes"
            && tx("full", ".omp/agent/AGENTS.md") == "# my omp notes"
            && tx("full", ".codex/config.toml") == "model = \"o3\"\n\n[mcp_servers.cxmine]\ncommand = \"mine\""
            && st.contains("Bash(rm -rf:*)")
            && st.contains("my-hook")
            && st.contains("\"MINE\"")
            && !["CLAUDE_AUTOCOMPACT", "statusLine", "kit", "skillOverrides"].iter().any(|x| st.contains(x))
            && !tx("full", ".claude.json").contains("gerrit")
            && !tx("full", ".claude.json").contains("deniedMcp")
            && tx("full", ".claude.json").contains("selfmcp")
            && !tx("full", ".omp/agent/mcp.json").contains("gerrit")
            && tx("full", ".omp/agent/mcp.json").contains("ompmine")
            && tx("full", ".omp/agent/config.yml") == "theme: dark\ncompaction:\n  thresholdPercent: 80"
            && starts(&f, "D home/.claude/skills/my-own ")
            && starts(&f, "D home/.claude/skills/npxed ")
            && !f.contains("skills/gerrit-review")
            && starts(&f, "D home/.agents/skills/mine ")
            && !["agentkit/state.tsv", "agentkit/machine.yaml", "agentkit/blocked.tsv", "agentkit/ctx", "agentkit/plugins"].iter().any(|x| f.contains(x))
            && !f.contains("hooks/pre/kit.js")
            && !f.contains(".codex/hooks.json"),
        &[&f],
    );
    let ls = [
        "claude plugin uninstall kit-mcp@kit --scope user",
        "claude plugin uninstall demo@kit --scope user",
        "codex plugin remove demo@kit",
        "omp plugin uninstall demo@kit --scope user",
        "claude plugin marketplace remove kit",
        "codex plugin marketplace remove kit",
        "omp plugin marketplace remove kit",
        "omp config reset compaction.thresholdPercent",
    ];
    let tf = tools("full");
    c.check("kit uninstall by kit-rs: each tool asked to take kit's plugins and marketplace out, omp's compact reset", ls.iter().all(|l| tf.iter().any(|x| x == l)), &[&tf.join("\n")]);
    let ne = ur("noend");
    c.check(
        "kit uninstall by kit-rs: a file it cannot change: the rest done, said, exit 1, state.tsv kept",
        rc_is(&ne, 1)
            && ne.contains("kit: 有的檔案 kit 沒辦法改（看上面），其他的已經拿掉；修好後再打一次  kit uninstall")
            && ne.contains("找不到結束標記")
            && ne.contains("agentkit/state.tsv")
            && !tx("noend", ".claude.json").contains("gerrit")
            && rc_is(&ur("tomlnoend"), 1),
        &[&ne, &ur("tomlnoend")],
    );
    let tfl = ur("toolfail");
    let tt = tools("toolfail");
    c.check(
        "kit uninstall by kit-rs: a tool that fails: said, its plugin and kit's marketplace for it kept",
        tfl.contains("kit: claude plugin uninstall demo@kit 沒成功：boom one boom two") && tfl.contains("agentkit/plugins/demo") && !tt.iter().any(|x| x == "claude plugin marketplace remove kit") && tt.iter().any(|x| x == "omp plugin marketplace remove kit"),
        &[&tfl],
    );
    c.check(
        "kit uninstall by kit-rs: Codex's own table moved out of kit's block (said); your own statusLine kept",
        has_l(&ur("keep"), "kit：Codex 自己加在 kit 那段裡的設定（例如信任資料夾）搬到那段外面了，kit 更新時不會再洗掉") && has_l(&tx("keep", ".codex/config.toml"), "[projects.\"/x\"]") && tx("ownstatus", ".claude/settings.json").contains("\"mine\""),
        &[&ur("keep"), &ur("ownstatus")],
    );
    c.check("kit uninstall by kit-rs: kit's lock: busy (said, exit 1), waited for", rc_is(&ur("busy"), 1) && ur("busy").contains("另一個 kit 正在跑") && ur("wait3").contains("等另一個 kit 跑完"), &[&ur("busy"), &ur("wait3")]);
    let sf = ur("self");
    c.check(
        "kit uninstall by kit-rs: --self (first) takes kit away too",
        has_l(&sf, "kit：kit 本身也移除了") && !sf.contains(".local/bin/kit") && !sf.contains("share/agentkit") && !ur("notself").contains("kit 本身也移除了"),
        &[&sf, &ur("notself")],
    );
    let gd = tx("gonedir", ".config/agentkit/dirs");
    let gl: Vec<&str> = gd.split('\n').collect();
    c.check(
        "kit uninstall by kit-rs: the folders list without the ones gone (blank lines stay), an instructions file only kit wrote gone",
        !ur("gonedir1").contains("agentkit/dirs") && gl.len() >= 2 && gl[0].is_empty() && gl[1] == "  " && !ur("onlykit").contains("omp/agent/AGENTS.md"),
        &[&ur("gonedir1"), &gd, &ur("onlykit")],
    );
    c.check("kit uninstall: not set up (no state.tsv): nothing to take out, exit 0", rc_is(&ur("bare"), 0), &[&ur("bare")]);
    let fo = ur("folder");
    let fl = ur("folderlink");
    let pn = cksum(b"# proj notes\n");
    c.check(
        "kit uninstall: a folder with its own (kit add --dir): kit's out of it, your CLAUDE.md there as it was, no .agentkit; one with a link out of it left as it is (said, exit 1, its line kept)",
        rc_is(&fo, 0)
            && fo.lines().any(|l| l.starts_with("F proj/CLAUDE.md ") && l.ends_with(&format!(" {pn}")))
            && !fo.lines().any(|l| ["proj/.agentkit", "proj2/.agentkit", "proj/.claude/skills/gerrit", "proj2/.claude/skills/gerrit", "proj/.agents", "proj2/.agents"].iter().any(|x| l.contains(x)))
            && !starts(&fo, "F proj2/CLAUDE.md")
            && !fo.contains("agentkit/dirs")
            && rc_is(&ur("odd_dir"), 0)
            && !ur("odd_dir").contains("proj/.agentkit")
            && rc_is(&fl, 1)
            && fl.contains("這個資料夾沒動")
            && starts(&fl, "F proj2/.agentkit ")
            && tx("folderlink", ".config/agentkit/dirs") == "T/un/proj2"
            && fl.contains("agentkit/state.tsv"),
        &[&fo, &fl, &ur("odd_dir")],
    );
    let mut odds = vec!["odd_json", "odd_glob", "odd_yaml", "odd_blocked", "odd_nul", "odd_mcpjson"];
    if !root {
        odds.push("odd_ro");
    }
    let badodd: Vec<&str> = odds
        .iter()
        .copied()
        .filter(|n| {
            let x = ur(n);
            !(rc_is(&x, 1) && x.contains("什麼都沒拿掉；修好後再打一次  kit uninstall") && starts(&x, "D home/.claude/skills/gerrit-review ") && x.contains("agentkit/state.tsv") && tools(n).is_empty())
        })
        .collect();
    let fall = c.read(&u.fall);
    c.check(
        "kit uninstall: what it cannot read or write (a JSON file, a name, omp yaml, blocked.tsv, NUL, a folder): said, exit 1, nothing taken out, no tool asked; none left to bash",
        badodd.is_empty() && !fall.lines().any(|l| l.starts_with("uninstall-odd")),
        &[&badodd.join(" "), &fall],
    );
    // kit-rs killed (SIGKILL: nothing let go) while it holds kit's lock (KIT_RS_TEST_PANIC_AFTER: after its first write): the
    // lock and its sync.lock.rs (the dead kit's pid) left; the next kit takes them away (lock_dead), not busy for 10 minutes.
    // One held by another kit (its sync.lock.rs a live pid) stays
    let kit = s(&c.kit_sh());
    let ks = format!("KIT_RS={}", s(&c.kit_rs()));
    let (o, e) = (t.join("lk.o"), t.join("lk.e"));
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(&u.p);
    full(&u);
    let rc = run_in(c, &u.p, &[format!("HOME={}", s(&u.h)), ks.clone(), "KIT_TEST=1".into(), "KIT_RS_TEST_PANIC_AFTER=1".into(), u.path()], &[kit.clone(), "uninstall".into()], None, &o, &e);
    let left = u.cf.join("sync.lock").is_dir() && u.cf.join("sync.lock.rs").is_file();
    let rc2 = run_in(c, &u.p, &[format!("HOME={}", s(&u.h)), ks.clone(), "KIT_LOCK_WAIT=0".into(), u.path()], &[kit.clone(), "uninstall".into()], None, &o, &e);
    c.check(
        "kit uninstall: kit-rs killed holding kit's lock: the next kit takes the lock (and the dead one's sync.lock.rs) away",
        rc > 128 && left && !c.read(&e).contains("另一個 kit 正在跑") && !u.cf.join("sync.lock").exists() && !u.cf.join("sync.lock.rs").exists(),
        &[&rc, &rc2, &left, &c.read(&e)],
    );
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(&u.p);
    full(&u);
    let _ = std::fs::create_dir(u.cf.join("sync.lock"));
    c.w(&u.cf.join("sync.lock.rs"), "1\n");
    let rc = run_in(c, &u.p, &[format!("HOME={}", s(&u.h)), ks, "KIT_LOCK_WAIT=0".into(), u.path()], &[kit, "uninstall".into()], None, &o, &e);
    c.check(
        "kit uninstall: another kit's lock left as it is (busy, exit 1)",
        rc == 1 && u.cf.join("sync.lock").is_dir() && c.read(&u.cf.join("sync.lock.rs")).trim_end() == "1",
        &[&rc, &c.read(&e)],
    );
    chmod_u(&t, 0o700);
}
