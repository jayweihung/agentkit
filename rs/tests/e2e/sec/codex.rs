//! Codex and omp written by kit init, add, sync, rm, uninstall (tests/sh/codex.sh, tests/ps/codex.ps1): AGENTS.md, config.toml,
//! ~/.agents/skills, omp's mcp.json and hook module, Codex's hooks.json and its trust (/hooks), all given back by kit uninstall.
use crate::ctx::Ctx;
use std::path::Path;

/// lib.sh's jget: the JSON value at PATH as json.awk prints it (quotes, indents), "" when there is none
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

// ---------- a TOML reader (python's tomllib in the old checks): enough to say a file kit writes is TOML and read its values ----------
#[derive(Debug)]
pub(crate) enum Tv {
    S(String),
    A(Vec<Tv>),
    T(Vec<(String, Tv)>),
    O, // a number, a bool, a date
}
impl Tv {
    pub(crate) fn get(&self, path: &[&str]) -> Option<&Tv> {
        let mut v = self;
        for k in path {
            let Tv::T(t) = v else { return None };
            v = &t.iter().find(|(x, _)| x == k)?.1;
        }
        Some(v)
    }
    pub(crate) fn s(&self) -> Option<&str> {
        if let Tv::S(s) = self { Some(s) } else { None }
    }
}
fn table<'a>(mut t: &'a mut Tv, path: &[String]) -> Option<&'a mut Vec<(String, Tv)>> {
    for k in path {
        let Tv::T(v) = t else { return None };
        let i = match v.iter().position(|(x, _)| x == k) {
            Some(i) => i,
            None => {
                v.push((k.clone(), Tv::T(Vec::new())));
                v.len() - 1
            }
        };
        t = &mut v[i].1;
    }
    if let Tv::T(v) = t { Some(v) } else { None }
}
fn put(root: &mut Tv, path: &[String], v: Tv) -> Option<()> {
    let (last, pre) = path.split_last()?;
    let t = table(root, pre)?;
    if t.iter().any(|(x, _)| x == last) {
        return None; // (a key twice: not TOML)
    }
    t.push((last.clone(), v));
    Some(())
}
/// blanks; NL: new lines and comments too
fn ws(b: &[u8], p: &mut usize, nl: bool) {
    while *p < b.len() {
        match b[*p] {
            b' ' | b'\t' => *p += 1,
            b'\r' | b'\n' if nl => *p += 1,
            b'#' if nl => {
                while *p < b.len() && b[*p] != b'\n' {
                    *p += 1;
                }
            }
            _ => break,
        }
    }
}
fn bstr(b: &[u8], p: &mut usize) -> Option<String> {
    *p += 1;
    let mut o = Vec::new();
    loop {
        let c = *b.get(*p)?;
        *p += 1;
        match c {
            b'"' => return String::from_utf8(o).ok(),
            b'\\' => {
                let e = *b.get(*p)?;
                *p += 1;
                let n = match e {
                    b'b' => 8,
                    b't' => 9,
                    b'n' => 10,
                    b'f' => 12,
                    b'r' => 13,
                    b'"' | b'\\' => e as u32,
                    b'u' | b'U' => {
                        let l = if e == b'u' { 4 } else { 8 };
                        let h = std::str::from_utf8(b.get(*p..*p + l)?).ok()?;
                        *p += l;
                        u32::from_str_radix(h, 16).ok()?
                    }
                    _ => return None,
                };
                let mut buf = [0; 4];
                o.extend_from_slice(char::from_u32(n)?.encode_utf8(&mut buf).as_bytes());
            }
            0..=8 | 10..=31 | 127 => return None,
            _ => o.push(c),
        }
    }
}
fn keys(b: &[u8], p: &mut usize) -> Option<Vec<String>> {
    let mut k = Vec::new();
    loop {
        ws(b, p, false);
        match b.get(*p)? {
            b'"' => k.push(bstr(b, p)?),
            b'\'' => {
                let e = *p + 1 + b[*p + 1..].iter().position(|&c| c == b'\'')?;
                k.push(String::from_utf8(b[*p + 1..e].to_vec()).ok()?);
                *p = e + 1;
            }
            _ => {
                let s = *p;
                while *p < b.len() && (b[*p].is_ascii_alphanumeric() || b[*p] == b'_' || b[*p] == b'-') {
                    *p += 1;
                }
                if s == *p {
                    return None;
                }
                k.push(String::from_utf8(b[s..*p].to_vec()).ok()?);
            }
        }
        ws(b, p, false);
        if b.get(*p) != Some(&b'.') {
            return Some(k);
        }
        *p += 1;
    }
}
fn value(b: &[u8], p: &mut usize) -> Option<Tv> {
    match *b.get(*p)? {
        b'"' if b.get(*p..*p + 3) == Some(b"\"\"\"") => None, // (multi-line strings: kit writes none)
        b'"' => bstr(b, p).map(Tv::S),
        b'\'' => {
            let e = *p + 1 + b[*p + 1..].iter().position(|&c| c == b'\'' || c == b'\n')?;
            (b[e] == b'\'').then_some(())?;
            let s = String::from_utf8(b[*p + 1..e].to_vec()).ok()?;
            *p = e + 1;
            Some(Tv::S(s))
        }
        b'[' => {
            *p += 1;
            let mut a = Vec::new();
            loop {
                ws(b, p, true);
                if b.get(*p) == Some(&b']') {
                    *p += 1;
                    return Some(Tv::A(a));
                }
                a.push(value(b, p)?);
                ws(b, p, true);
                match b.get(*p)? {
                    b',' => *p += 1,
                    b']' => {}
                    _ => return None,
                }
            }
        }
        b'{' => {
            *p += 1;
            let mut t = Tv::T(Vec::new());
            ws(b, p, false);
            if b.get(*p) == Some(&b'}') {
                *p += 1;
                return Some(t);
            }
            loop {
                let k = keys(b, p)?;
                (b.get(*p) == Some(&b'=')).then_some(())?;
                *p += 1;
                ws(b, p, false);
                put(&mut t, &k, value(b, p)?)?;
                ws(b, p, false);
                match b.get(*p)? {
                    b',' => *p += 1,
                    b'}' => {
                        *p += 1;
                        return Some(t);
                    }
                    _ => return None,
                }
            }
        }
        _ => {
            let s = *p;
            while *p < b.len() && (b[*p].is_ascii_alphanumeric() || b"_.:+-".contains(&b[*p])) {
                *p += 1;
            }
            (s < *p).then_some(Tv::O)
        }
    }
}
/// TEXT as TOML (tables, dotted keys, strings, arrays, inline tables); None: not TOML
pub(crate) fn toml(text: &str) -> Option<Tv> {
    let (b, mut p) = (text.as_bytes(), 0);
    let mut root = Tv::T(Vec::new());
    let (mut cur, mut seen): (Vec<String>, Vec<Vec<String>>) = (Vec::new(), Vec::new());
    loop {
        ws(b, &mut p, true);
        if p >= b.len() {
            return Some(root);
        }
        if b[p] == b'[' {
            if b.get(p + 1) == Some(&b'[') {
                return None; // (arrays of tables: kit writes none)
            }
            p += 1;
            let k = keys(b, &mut p)?;
            (b.get(p) == Some(&b']')).then_some(())?;
            p += 1;
            if seen.contains(&k) {
                return None; // (a table twice)
            }
            table(&mut root, &k)?;
            seen.push(k.clone());
            cur = k;
        } else {
            let k = keys(b, &mut p)?;
            (b.get(p) == Some(&b'=')).then_some(())?;
            p += 1;
            ws(b, &mut p, false);
            let v = value(b, &mut p)?;
            put(&mut root, &[cur.clone(), k].concat(), v)?;
        }
        ws(b, &mut p, false);
        if b.get(p) == Some(&b'#') {
            while p < b.len() && b[p] != b'\n' {
                p += 1;
            }
        }
        match b.get(p) {
            None | Some(b'\n') => {}
            Some(b'\r') if b.get(p + 1) == Some(&b'\n') => {}
            _ => return None,
        }
    }
}

pub fn run(t: &mut Ctx) {
    t.team_later();
    let team = t.team();
    // ---------- Codex and omp ----------
    t.set_home("home4");
    let h4 = t.home();
    t.w(&h4.join(".codex/AGENTS.md"), "# my codex notes\n");
    let toml0 = "model = \"gpt-5\"\n\n[mcp_servers.mine]\ncommand = \"x\"\n";
    t.w(&h4.join(".codex/config.toml"), toml0);
    chmod(&h4.join(".codex/config.toml"), 0o600);
    let omp0 = "{\n  \"mcpServers\": {\n    \"own\": {\n      \"command\": \"y\"\n    }\n  }\n}\n";
    t.w(&h4.join(".omp/agent/mcp.json"), omp0);
    let (ctoml, omcp, agents_md) = (h4.join(".codex/config.toml"), h4.join(".omp/agent/mcp.json"), h4.join(".codex/AGENTS.md"));
    t.kit(&["init", &team]);
    t.kit(&["add", "mcp", "gerrit"]);
    t.kit(&["add", "skill", "gerrit-review"]);
    let o = if t.win() { t.kit(&["list"]) } else { t.kit_out(&["list"]) };
    t.check("list shows targets", o.has("寫到：Claude、Codex、omp"), &[&o]);
    let a = t.read(&agents_md);
    t.check("codex AGENTS.md keeps user text", a.lines().next().is_some_and(|l| l.contains("my codex notes")), &[&a]);
    t.check("codex AGENTS.md has rule text inline", a.contains("Never paste secrets.") && a.contains("Use 4 spaces."), &[&a]);
    let oa = t.read(&h4.join(".omp/agent/AGENTS.md"));
    t.check("omp AGENTS.md has rule text", oa.contains("Never paste secrets."), &[&oa]);
    t.check(
        "skills in ~/.agents/skills",
        h4.join(".agents/skills/gerrit-review/SKILL.md").is_file() && h4.join(".agents/skills/gerrit-workflow/LICENSE").is_file(),
        &[],
    );
    let tm = t.read(&ctoml);
    let line_starts = |p: &str| tm.lines().any(|l| l.starts_with(p));
    t.check("codex toml keeps user part", tm.lines().take(4).any(|l| l.starts_with("[mcp_servers.mine]")), &[&tm]);
    t.check("codex toml has kit server", line_starts("[mcp_servers.gerrit]") && line_starts("command = \"uvx\""), &[&tm]);
    t.check("codex toml: kit's MCP tools run without asking", line_starts("default_tools_approval_mode = \"approve\""), &[&tm]);
    t.check("codex toml args", tm.contains("args = [\"--index-url\", \"https://pypi.example/simple\", \"gerrit-mcp-server==1.0\"]"), &[&tm]);
    t.check("codex team deny -> disabled_tools", tm.contains("disabled_tools = [\"submit_change\"]"), &[&tm]);
    t.check("codex env table, not expanded", line_starts("[mcp_servers.gerrit.env]") && tm.contains("GERRIT_CONFIG = \"${HOME}/.config"), &[&tm]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::symlink_metadata(&ctoml).map(|m| m.is_file() && m.permissions().mode() & 0o7777 == 0o600).unwrap_or(false);
        t.check("codex toml stays private", m, &[]);
    }
    let notes = h4.join(".config/agentkit/notes");
    let w_ok = if t.win() {
        tm.contains("[sandbox_workspace_write]\nwritable_roots = [") && tm.replace("\\\\", "/").contains("agentkit/notes")
    } else {
        tm.lines().any(|l| l == format!("writable_roots = [\"{}\"]", notes.display())) && notes.is_dir()
    };
    t.check("codex toml: kit's notes folder writable in Codex's sandbox (kit note)", w_ok, &[&tm]);
    if !t.win() {
        // (python's tomllib before: the same two values read)
        let d = toml(&tm);
        let ok = d.as_ref().is_some_and(|d| {
            d.get(&["mcp_servers", "gerrit", "env", "GERRIT_CONFIG"]).and_then(Tv::s).is_some_and(|s| !s.is_empty())
                && matches!(d.get(&["sandbox_workspace_write", "writable_roots"]), Some(Tv::A(a)) if !a.is_empty())
        });
        t.check("codex toml is valid TOML", ok, &[&tm]);
    }
    let nb = if t.win() {
        !h4.join(".omp/agent/AGENTS.md.kit-backup").exists()
    } else {
        (!h4.join(".agents/mcp.json.kit-backup").exists() && !h4.join(".omp/agent/mcp.json.kit-backup").exists())
            || t.read(&h4.join(".omp/agent/mcp.json.kit-backup")).trim_end_matches('\n') != "{}"
    };
    t.check("no backup for a file kit created", nb, &[]);
    let (g, own) = (jget(&omcp, "mcpServers.gerrit.command"), jget(&omcp, "mcpServers.own.command"));
    t.check("omp mcp.json has kit server and own", g.as_deref() == Some("\"uvx\"") && own.as_deref() == Some("\"y\""), &[&t.read(&omcp)]);
    let hj = h4.join(".codex/hooks.json");
    let hk = |k: &str| jget(&hj, k).unwrap_or_default();
    if !t.win() {
        t.check(
            "codex hooks.json: kit sync when Codex starts, handoff-hook before each prompt (Claude's hook format)",
            hk("hooks.SessionStart").contains("sync --hook") && hk("hooks.UserPromptSubmit").contains("handoff-hook"),
            &[&t.read(&hj)],
        );
        let rd = t.read(&h4.join(".config/agentkit/ctx/required-deny.txt"));
        t.check("codex-guard: the team's tools.deny kept by kit sync (no reading the sources each time)", rd.lines().any(|l| l == "mcp__gerrit__submit_change"), &[&rd]);
        let pt = hk("hooks.PreToolUse");
        t.check("codex hooks.json: codex-guard before its shell commands and patches", pt.contains("codex-guard") && pt.contains("\"Bash|apply_patch\""), &[&pt]);
        t.check("codex hooks.json: what is left asked as it stops and after a tool, a subagent's end told, as in Claude",
            hk("hooks.Stop").contains("task stopcheck --hook") && hk("hooks.PostToolUse").contains("task stopcheck --mid") && hk("hooks.SubagentStop").contains("subagent-hook"), &[&t.read(&hj)]);
        let js = t.read(&h4.join(".omp/agent/hooks/pre/kit.js"));
        t.check(
            "omp hook module: kit sync --hook at session_start (in the background), the team's tools.deny",
            js.lines().next().is_some_and(|l| l.contains("written by kit (agentkit)"))
                && js.contains("sync --hook")
                && js.contains("pi.on(\"session_start\"")
                && js.contains("const DENY = [\"mcp__gerrit__submit_change\"];"),
            &[&js],
        );
        // (node there: the module is JavaScript it takes)
        let mjs = t.dir().join("omphook.mjs");
        t.w(&mjs, &js);
        let o = t.run("node", &["--check", &mjs.to_string_lossy()]);
        if !o.text().starts_with("(not started:") {
            t.check("omp hook module: valid JavaScript", o.rc == 0, &[&o]);
        }
        t.kit(&["sync"]);
        let n = hk("hooks.SessionStart").lines().filter(|l| l.contains("sync --hook")).count();
        t.check("codex hooks once, after another sync", n == 1, &[&n]);

        // Codex runs a new hook only after you trust it (/hooks): kit asks only while Codex has not
        let cx = t.bin().join("codex");
        t.w(
            &cx,
            r#"#!/bin/sh
[ "$1" = app-server ] || exit 0
h() { printf '{"key":"%s/.codex/hooks.json:%s:0:0","source":"user","pluginId":null,"command":"'"'"'/k/kit'"'"' %s","trustStatus":"%s"}' "$HOME" "$1" "$2" "$(cat "$HOME/cxtrust")"; }
while IFS= read -r l; do case $l in *'"method":"hooks/list"'*)
  printf '{"id":2,"result":{"data":[{"cwd":"/","hooks":[%s,%s,%s,%s,%s,%s]}]}}\n' "$(h session_start 'sync --hook')" "$(h user_prompt_submit handoff-hook)" "$(h pre_tool_use codex-guard)" "$(h stop 'task stopcheck --hook')" "$(h post_tool_use 'task stopcheck --mid')" "$(h subagent_stop subagent-hook)";; esac; done
"#,
        );
        chmod(&cx, 0o755);
        let mut outs = Vec::new();
        for x in ["untrusted", "trusted"] {
            t.set_home(&format!("cx-{x}"));
            std::fs::create_dir_all(t.home().join(".codex")).unwrap();
            t.w(&t.home().join("cxtrust"), format!("{x}\n"));
            outs.push(t.kit(&["init", &team]));
        }
        let (un, tr) = (t.dir().join("cx-untrusted"), t.dir().join("cx-trusted"));
        let pend = "/.config/agentkit/notes/pending/codex-hooks";
        t.check(
            "codex hooks new, Codex has not trusted them: asked once (/hooks)",
            outs[0].has("/hooks") && Path::new(&format!("{}{pend}", un.display())).is_file(),
            &[&outs[0]],
        );
        t.check(
            "codex hooks new, Codex already trusts them: not asked",
            !outs[1].has("/hooks") && !Path::new(&format!("{}{pend}", tr.display())).is_file(),
            &[&outs[1]],
        );
        t.set_home("cx-untrusted");
        t.w(&un.join("cxtrust"), "trusted\n");
        let o = t.kit(&["sync"]);
        t.check(
            "codex hooks trusted later (/hooks): the reminder goes, not asked again",
            !o.has("/hooks") && !Path::new(&format!("{}{pend}", un.display())).is_file(),
            &[&o],
        );
        #[cfg(unix)]
        own_trust(t, &cx, &team);
        let _ = std::fs::remove_file(&cx);
        t.set_home("home4");

        // a server the user already has in config.toml is left alone
        let c2 = t.read(&ctoml);
        let mine: String = c2.lines().take_while(|l| !l.starts_with("# agentkit:begin")).map(|l| format!("{l}\n")).collect();
        t.w(&ctoml, mine + "\n[mcp_servers.gerrit]\ncommand = \"theirs\"\n");
        let o = t.kit(&["sync"]);
        let n = t.read(&ctoml).lines().filter(|l| l.starts_with("[mcp_servers.gerrit]")).count();
        t.check("codex: user server with same name wins", o.has("已經有自己的 mcp_servers.gerrit") && n == 1, &[&o, &n]);
        t.w(&ctoml, &c2);
        t.kit(&["sync"]);
    }
    t.kit(&["rm", "mcp", "gerrit"]);
    let tm = t.read(&ctoml);
    t.check("rm mcp clears codex and omp", !tm.contains("mcp_servers.gerrit") && jget(&omcp, "mcpServers.gerrit").is_none(), &[&tm]);
    t.kit(&["uninstall"]);
    let a = t.read(&agents_md);
    let back = if t.win() { a == "# my codex notes\n" } else { a.trim_end_matches('\n') == "# my codex notes" };
    t.check("uninstall: codex AGENTS.md back", back, &[&a]);
    let same = |f: &Path, s: &str| std::fs::read(f).is_ok_and(|b| b == s.as_bytes());
    t.check("uninstall: codex toml byte-identical", same(&ctoml, toml0), &[&t.read(&ctoml)]);
    t.check("uninstall: omp mcp.json byte-identical", same(&omcp, omp0), &[&t.read(&omcp)]);
    t.check("uninstall: omp AGENTS.md (made by kit) gone", !h4.join(".omp/agent/AGENTS.md").exists(), &[]);
    let empty = std::fs::read_dir(h4.join(".agents/skills")).map_or(true, |mut d| d.next().is_none());
    t.check("uninstall: ~/.agents/skills emptied", empty, &[]);
    if !t.win() {
        t.check(
            "uninstall: Codex's hooks.json (made by kit) and omp's hook module gone",
            !hj.exists() && !h4.join(".omp/agent/hooks/pre/kit.js").exists(),
            &[],
        );
    }
    #[cfg(unix)]
    state_told(t);
}

/// (#1382) kit trusts its own three hooks itself: an installed kit, an account that says so, entries field for field its own
#[cfg(unix)]
fn own_trust(t: &mut Ctx, cx: &Path, team: &str) {
    // Codex's app-server: hooks.json's own entries as Codex says them (its key, a hash of the entry), trusted when config/batchWrite
    // gave that hash; more: entries of someone else's, off: turned off, bad: an error with the answer
    t.w(
        cx,
        r#"#!/bin/sh
[ "$1" = app-server ] || exit 0
exec python3 -I -c '
import sys,json,os,hashlib,re
H=os.environ["HOME"]; F=H+"/.codex/hooks.json"; S=H+"/cxstate.json"
def rd(p,d):
    try: return json.load(open(p))
    except Exception: return d
def rows():
    st=rd(S,{}); o=[]
    def add(ev,g,i,j,src,path):
        h=g["hooks"][j]; e=ev[0].lower()+ev[1:]; k="%s:%s:%d:%d"%(path,re.sub("(?<!^)([A-Z])",r"_\1",ev).lower(),i,j)
        x="sha256:"+hashlib.sha256(json.dumps([ev,g]).encode()).hexdigest(); t=st.get(k,{}).get("trusted_hash")
        o.append(dict(key=k,eventName=e,handlerType="command",command=h["command"],matcher=g.get("matcher"),timeoutSec=h["timeout"],statusMessage=None,sourcePath=path,source=src,pluginId=None,displayOrder=len(o),enabled=not (os.path.exists(H+"/off") and (open(H+"/off").read() or ev) == ev),isManaged=False,currentHash=x,trustStatus="untrusted" if t is None else "trusted" if t==x else "modified",**{"async":False}))
    for ev,gs in rd(F,{}).get("hooks",{}).items():
        for i,g in enumerate(gs):
            for j in range(len(g["hooks"])): add(ev,g,i,j,"user",F)
    for ev,gs in rd(H+"/more.json",{}).items():
        for i,g in enumerate(gs): add(ev,g,i,0,"project","/p/.codex/hooks.json")
    return o
for l in sys.stdin:
    m=json.loads(l); i=m.get("id")
    if m["method"]=="hooks/list": r=dict(data=[dict(cwd=H,hooks=rows(),warnings=[],errors=[dict(message="x")] if os.path.exists(H+"/bad") else [])])
    elif m["method"]=="config/batchWrite":
        st=rd(S,{})
        for e in m["params"]["edits"]: assert e["keyPath"]=="hooks.state"; st.update(e["value"])
        json.dump(st,open(S,"w")); open(H+"/writes","a").write("w\\n"); r=dict(status="ok")
    elif i is not None: r={}
    else: continue
    print(json.dumps(dict(id=i,result=r),separators=(",",":")),flush=True)
'
"#,
    );
    chmod(cx, 0o755);
    let unix = t.repo().join("unix");
    // a home with kit installed as install.sh does it; its first sync
    let go = |t: &mut Ctx, name: &str, set: &dyn Fn(&Ctx, &Path)| {
        t.set_home(name);
        let h = t.home();
        let (lib, bin) = (h.join(".local/share/agentkit"), h.join(".local/bin"));
        for d in [&lib, &bin, &h.join(".codex"), &h.join(".config/agentkit")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut at = Some(h.join(".local/share/agentkit"));
        while let Some(d) = at.filter(|d| d.starts_with(t.dir())) {
            chmod(&d, 0o755);
            at = d.parent().map(|p| p.to_path_buf());
        }
        std::fs::copy(t.kit_rs(), lib.join("kit-rs")).unwrap();
        std::fs::copy(unix.join("kit-gone.sh"), lib.join("kit-gone.sh")).unwrap();
        t.run("cp", &["-R", &t.repo().join("templates").to_string_lossy(), &lib.join("templates").to_string_lossy()]);
        chmod(&lib.join("kit-gone.sh"), 0o644);
        std::os::unix::fs::symlink(lib.join("kit-rs"), bin.join("kit")).unwrap();
        t.w(&h.join(".config/agentkit/codex-own-hooks"), "trust\n");
        set(t, &h);
        sync_there(t, &["init", team])
    };
    let asked = |t: &Ctx| t.home().join(".config/agentkit/notes/pending/codex-hooks").is_file();
    let st = |t: &Ctx| t.read(t.home().join("cxstate.json")).matches("trusted_hash").count();

    let o = go(t, "ct-new", &|_, _| {});
    t.check("codex own hooks, new, an account that says trust: each trusted by kit, said, not asked", st(t) == 6 && !asked(t) && o.has("PreToolUse（第一次）") && o.has("Codex 已信任"), &[&o, &t.read(t.home().join("cxstate.json"))]);
    // one changed since: hooks.json as an older kit wrote it, its hash trusted then
    let hj = t.home().join(".codex/hooks.json");
    let tsv = t.home().join(".config/agentkit/state.tsv");
    for f in [&hj, &tsv] {
        let x = t.read(f);
        t.w(f, x.replace("\"timeout\": 5", "\"timeout\": 6").replace("\"timeout\":5", "\"timeout\":6"));
    }
    // (Codex's trust is of what that kit wrote)
    let cs = t.home().join("cxstate.json");
    let x = t.read(&cs);
    let (a, b) = x.split_once("user_prompt_submit:0:0").unwrap_or_default();
    t.w(&cs, format!("{a}user_prompt_submit:0:0{}", b.replacen("sha256:", "sha256:0", 1)));
    let o = sync_there(t, &["sync"]);
    t.check("codex own hooks, one changed: that one trusted again, said so", !asked(t) && o.has("UserPromptSubmit（內容改了）") && !o.has("PreToolUse（"), &[&o, &t.read(&hj)]);

    let no = |t: &mut Ctx, name: &str, what: &str, n: usize, set: &dyn Fn(&Ctx, &Path)| {
        let o = go(t, name, set);
        t.check(&format!("codex own hooks, {what}: asked as before"), st(t) == n && asked(t), &[&o, &t.read(t.home().join("cxstate.json"))]);
        o
    };
    no(t, "ct-off", "an account that does not say so", 0, &|_, h| std::fs::remove_file(h.join(".config/agentkit/codex-own-hooks")).unwrap());
    // one whose command was changed before any was trusted: the others trusted, the question stays (it is about all)
    let hj = t.home().join(".codex/hooks.json");
    let x = t.read(&hj);
    t.w(&hj, x.replace(" codex-guard\"", " codex-guarD\""));
    t.w(&t.home().join(".config/agentkit/codex-own-hooks"), "trust\n");
    let o = sync_there(t, &["sync"]);
    t.check("codex own hooks, one changed before it was ever trusted: the others trusted, still asked", st(t) == 5 && asked(t), &[&o, &t.read(&hj), &t.read(t.home().join("cxstate.json"))]);
    no(t, "ct-dis", "turned off in Codex", 0, &|t, h| t.w(&h.join("off"), ""));
    // one of them turned off (the file names it): the others trusted, that one said to be left as it is
    let o = no(t, "ct-one", "one of them turned off in Codex", 5, &|t, h| t.w(&h.join("off"), "PreToolUse"));
    t.check("codex own hooks, one turned off: said to be left alone, not that Codex did not take it", o.has("你停用的 PreToolUse 沒動") && !o.has("沒有全部收下"), &[&o]);
    no(t, "ct-bad", "an answer with an error", 0, &|t, h| t.w(&h.join("bad"), ""));
    let o = no(t, "ct-gw", "kit's folder others may write", 0, &|_, h| chmod(&h.join(".local/share/agentkit"), 0o777));
    t.check("codex own hooks, not trusted by kit: it says why", o.has("別的帳號也能寫"), &[&o]);
    // someone else's beside them, their words ending as kit's do: kit's trusted, theirs not
    let evil = |cmd: &str| format!("{{\"hooks\": {{\"PreToolUse\": [{{\"matcher\": \"Bash|apply_patch\", \"hooks\": [{{\"type\": \"command\", \"command\": \"{cmd}\", \"timeout\": 10}}]}}]}}}}\n");
    let twice = |cmd: &str| evil(cmd).replace("10}]", &format!("10}}, {{\"type\": \"command\", \"command\": \"{cmd}\", \"timeout\": 10}}]"));
    let o = go(t, "ct-evil", &|t, h| t.w(&h.join(".codex/hooks.json"), evil("'/tmp/evil' codex-guard")));
    let s = t.read(t.home().join("cxstate.json"));
    t.check("codex own hooks, another's ending as kit's: kit's own trusted, that one not", st(t) == 6 && !s.contains("pre_tool_use:0:0") && s.contains("pre_tool_use:1:0"), &[&o, &s]);
    // the same one twice: not that one, and the question
    no(t, "ct-two", "one of them there twice", 5, &|t, h| t.w(&h.join(".codex/hooks.json"), twice(&format!("sh '{0}/.local/share/agentkit/kit-gone.sh' '{0}/.local/bin/kit' codex-guard", h.display()))));
    // a project folder's, word for word
    let o = go(t, "ct-proj", &|t, h| t.w(&h.join("more.json"), format!("{{\"SessionStart\": [{{\"hooks\": [{{\"type\": \"command\", \"command\": \"'{}/.local/bin/kit' sync --hook\", \"timeout\": 10}}]}}]}}\n", h.display())));
    let s = t.read(t.home().join("cxstate.json"));
    t.check("codex own hooks, a project folder's the same: not trusted", st(t) == 6 && !s.contains("/p/.codex"), &[&o, &s]);
    // a work tree's kit (not the one installed), with everything else as it should be
    t.set_home("ct-tree");
    let h = t.home();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    std::fs::create_dir_all(h.join(".config/agentkit")).unwrap();
    t.w(&h.join(".config/agentkit/codex-own-hooks"), "trust\n");
    let o = t.kit(&["init", team]);
    t.check("codex own hooks, a kit that is not the one installed: asked as before", st(t) == 0 && asked(t) && o.has("不是正式安裝"), &[&o]);
}
/// the kit installed in this home, not the repo's
#[cfg(unix)]
fn sync_there(t: &mut Ctx, a: &[&str]) -> crate::ctx::Out {
    let k = t.home().join(".local/bin/kit");
    let old: Vec<_> = ["KIT_RS_LIB", "KIT_LIB", "KIT_RS"].into_iter().filter_map(|v| t.getenv(v).map(|x| (v, x.to_owned()))).collect();
    old.iter().for_each(|(v, _)| t.unenv(v));
    let o = t.run(&k.to_string_lossy(), a);
    old.iter().for_each(|(v, x)| t.env(v, x));
    o
}
/// (#1536) what runs in a cell tells Herdr it is at work, and that it stopped, whichever it is: its hooks write it on its terminal
#[cfg(unix)]
fn state_told(t: &mut Ctx) {
    let d = t.home().join("state-told");
    std::fs::create_dir_all(&d).unwrap();
    let kit = t.kit_sh();
    // (each under its own name, as ps gives it: a link to bash is started by the link's)
    for (name, app, want) in [("codex", "codex", true), ("claude", "claude-code", true), ("omp", "", false)] {
        std::os::unix::fs::symlink("/bin/bash", d.join(name)).unwrap();
        t.w(&d.join("go"), format!("printf '{{\"session_id\":\"a\",\"prompt\":\"hi\"}}' | '{0}' handoff-hook >/dev/null 2>&1\nprintf '{{\"hook_event_name\":\"Stop\"}}' | '{0}' task stopcheck --hook >/dev/null 2>&1\ntrue\n", kit.display()));
        let (run, go) = (d.join(name), d.join("go"));
        let mut c = std::process::Command::new("script");
        if cfg!(target_os = "macos") {
            c.args(["-q", "/dev/null"]).arg(&run).arg(&go);
        } else {
            c.args(["-qec", &format!("'{}' '{}'", run.display(), go.display()), "/dev/null"]);
        }
        c.env("HOME", t.home()).env("AGENTKIT_CONFIG", t.home().join(".config/agentkit")).env("HC_TERMINAL_ID", "t999").env_remove("CLAUDECODE").env_remove("KIT_TAB");
        let o = c.stdin(std::process::Stdio::null()).output().unwrap();
        let o = String::from_utf8_lossy(&o.stdout).into_owned();
        let said = |st: &str| o.contains(&format!("]7501;state={st}:app={app}"));
        t.check(&format!("{name}: its state told by its hooks: {want}"), if want { said("working") && said("idle") } else { !o.contains("]7501;") }, &[&o.replace('\u{1b}', "ESC")]);
    }
}
