//! kit init (#291): the bytes, files and exit codes of unix/kit's cmd_init, handed over at the top of unix/kit. kit sync's
//! apply_claude here too (apply): each of its parts run as unix/kit's rs_sync runs it, this kit-rs again, one process each.
//! Exit 3: not done here, nothing written or said yet (unix/kit does it; a [code] of tests/rs-todo.txt). Exit 4: begun, a
//! part of kit sync not done by kit-rs (it said 3, or crashed): unix/kit does the whole command again (each part is done the
//! same way twice: what kit-rs finished is found as it is).
use crate::check::{is_url, real_dir, Ck};
use crate::items::State;
use crate::sh::{put, B};
use crate::sync_files::Paths;
use crate::task_w::fallback;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// $(…): the trailing new lines taken off
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
fn os(b: &[u8]) -> std::ffi::OsString {
    use crate::os::OsStrExt;
    std::ffi::OsStr::from_bytes(b).to_os_string()
}
/// say : its words on stdout (--json: stderr, as json_mode's fd 1), not with QUIET
fn say(json: bool, m: &[u8]) {
    if env("QUIET").is_empty() {
        put(json, &cat(&[m, b"\n"]));
    }
}
/// die, die_c : "kit: M" on stderr, --json: {"error": …} on stdout; exit 1
fn die(json: bool, code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        let j = crate::sh::json_s;
        put(false, &cat(&[b"{\"error\": {\"code\": ", &j(code.as_bytes()), b", \"message\": ", &j(m), b"}}\n"]));
    }
    1
}
/// a word bash's for x in $(…) would split or glob
fn odd_word(x: &[u8]) -> bool {
    x.is_empty() || x.iter().any(|c| b" \t\n*?[".contains(c))
}

/// sync.lock, as unix/kit takes it before kit init, add, rm (given back when kit-rs ends: bash's on_exit)
struct Lock(Option<PathBuf>);
impl Drop for Lock {
    fn drop(&mut self) {
        if let Some(l) = self.0.take() {
            let _ = std::fs::remove_dir(l);
        }
    }
}
fn lock(json: bool) -> Result<Lock, i32> {
    let conf = crate::Kit::from_env().conf;
    match crate::agents::take_lock(&conf) {
        Ok(l) => Ok(Lock(l)),
        Err(c) => {
            // (agents.rs said it: --json's error too)
            if json {
                let m = cat(&["另一個 kit 正在跑（".as_bytes(), &crate::sh::pb(&conf.join("sync.lock")), "），等它跑完再試一次".as_bytes()]);
                let j = crate::sh::json_s;
                put(false, &cat(&[b"{\"error\": {\"code\": \"busy\", \"message\": ", &j(&m), b"}}\n"]));
            }
            Err(c)
        }
    }
}

// ---------- kit sync's parts (unix/kit's rs_sync): this kit-rs again, QUIET ONLY ALL as given, FORCE empty ----------
pub(crate) struct Parts {
    /// --json: their stdout to stderr (json_mode's fd 1)
    pub json: bool,
}
impl Parts {
    /// one part; IN: its stdin (bash's <<< "$x": x and a new line), else this one's; CAP: its stdout taken ($(…)); Err: not done (4)
    fn run(&self, a: &[&[u8]], envs: &[(&str, &[u8])], input: Option<&[u8]>, cap: bool) -> Result<B, i32> {
        let me = std::env::current_exe().map_err(|_| 4)?;
        let mut c = Command::new(me);
        c.args(a.iter().map(|x| os(x))).env("FORCE", "");
        for (k, v) in envs {
            c.env(k, os(v));
        }
        if input.is_some() {
            c.stdin(Stdio::piped());
        }
        if cap {
            c.stdout(Stdio::piped());
        } else if self.json {
            use std::os::fd::AsFd;
            c.stdout(Stdio::from(std::io::stderr().as_fd().try_clone_to_owned().map_err(|_| 4)?));
        }
        let mut ch = c.spawn().map_err(|_| 4)?;
        if let Some(i) = input {
            use std::io::Write;
            let mut si = ch.stdin.take().ok_or(4)?;
            let i = cat(&[i, b"\n"]);
            let w = std::thread::spawn(move || {
                let _ = si.write_all(&i);
            });
            let o = ch.wait_with_output().map_err(|_| 4)?;
            let _ = w.join();
            return if o.status.success() { Ok(o.stdout) } else { Err(4) };
        }
        let o = ch.wait_with_output().map_err(|_| 4)?;
        if o.status.success() { Ok(o.stdout) } else { Err(4) }
    }
    /// apply_claude : the account's rules, skills, MCP, Codex's and omp's, the hooks, plugins, what kit turns off,
    /// settings.json, the version record, in bash's order
    pub fn apply_claude(&self) -> Result<(), i32> {
        let p = Paths::from_env();
        let want = chomp(self.run(&[b"sync-want"], &[], None, true)?);
        let pick = |k: &[u8]| -> B { want.split(|&c| c == b'\n').filter_map(|l| l.strip_prefix(k)).collect::<Vec<_>>().join(&b'\n') };
        let (skills, mcps, plugins) = (pick(b"skill:"), pick(b"mcp:"), pick(b"plugin:"));
        self.run(&[b"sync-rules"], &[], Some(&want), false)?;
        self.run(&[b"sync-skills", &cat(&[&p.claude_dir, b"/skills"]), b"skill"], &[], Some(&skills), false)?;
        self.run(&[b"sync-claude-mcp"], &[], Some(&mcps), false)?;
        if p.has_codex() || p.has_omp() {
            self.run(&[b"sync-skills", &cat(&[&p.home, b"/.agents/skills"]), b"skill.agents"], &[], Some(&skills), false)?;
        }
        if p.has_omp() {
            self.run(&[b"sync-mcp-json", &cat(&[&p.omp_dir, b"/mcp.json"]), b"mcp.omp"], &[], Some(&mcps), false)?;
        }
        let plan = chomp(self.run(&[b"block-plan"], &[], None, true)?);
        let compact = chomp(self.run(&[b"sync-compact"], &[], None, true)?);
        if p.has_codex() {
            self.run(&[b"sync-codex"], &[("KIT_PLAN", &plan), ("KIT_COMPACT", &compact)], Some(&mcps), false)?;
        }
        self.run(&[b"sync-hooks"], &[("KIT_COMPACT", &compact)], None, false)?;
        self.run(&[b"sync-plugins"], &[], Some(&plugins), false)?;
        self.run(&[b"sync-blocks"], &[("KIT_PLAN", &plan)], None, false)?;
        self.run(&[b"claude-settings"], &[("KIT_COMPACT", &compact)], None, false)?;
        self.ver_record()
    }
    pub fn ver_record(&self) -> Result<(), i32> {
        self.run(&[b"ver-record"], &[], None, false).map(|_| ())
    }
}

// ---------- kit init ----------
/// kit init SOURCE... : 0, 1 (said), 3 (bash's: --approvals, --signers, a name bash reads its own way), 4 (bash again)
pub fn init_main(a: &[B]) -> i32 {
    if a.iter().any(|x| x == b"--approvals" || x == b"--signers") {
        return fallback("init-odd"); // (root's machines: kit approve's; bash's)
    }
    if a.iter().any(|x| x == b"-" || x.contains(&b'\n')) || !env("CDPATH").is_empty() {
        return fallback("init-odd"); // (cd - , a source of two lines, CDPATH's cd: bash's own way)
    }
    let _l = match lock(false) {
        Ok(l) => l,
        Err(c) => return c,
    };
    if a.is_empty() {
        return die(false, "error", "用法：kit init <網址或資料夾> [更多來源...] [--approvals <repo> --signers <檔>]".as_bytes());
    }
    let mut srcs: Vec<B> = Vec::new();
    for s in a {
        if has_creds(s) {
            return die(false, "error", &cat(&["網址裡有帳號或 token（".as_bytes(), &crate::sync_src::url_safe(s), "）：不要把密碼放進網址，先用 git clone 登入一次（Git 的認證管理會記住），再用不含帳號的網址".as_bytes()]));
        }
        let s = if is_url(s) { s.clone() } else {
            match real_dir(s) {
                Some(d) => d,
                None => return die(false, "error", "找不到資料夾：".as_bytes()), // (bash's s=$(real_dir "$s") || die …$s: s empty by then)
            }
        };
        srcs.push(s);
    }
    let k = crate::Kit::from_env();
    let conf = crate::sh::pb(&k.conf);
    let machine = cat(&[&conf, b"/machine.yaml"]);
    if !crate::sync_src::write_machine(&conf, &machine, &srcs, &[], &[], b"", b"") {
        return die(false, "error", &cat(&["沒辦法寫 ".as_bytes(), &machine]));
    }
    let ks = { let x = env("AGENTKIT_SOURCES"); if x.is_empty() { cat(&[&env("HOME"), b"/agentkit"]) } else { x } };
    let parts = Parts { json: false };
    // rs_fetch: 0 done; 5: it stopped kit (said); else bash's (the whole of kit init again)
    let me = match std::env::current_exe() { Ok(m) => m, Err(_) => return 4 };
    let f = Command::new(me).arg("sync-fetch").env("KIT_INIT", "1").env("JSON_OUT", "").env("KIT_RS_SRC", os(&ks)).env("KIT_RS_MACHINE", os(&machine))
        .env("KIT_RS_APPROVALS", "").env("KIT_RS_SIGNERS", "").status();
    match f.ok().and_then(|s| s.code()) {
        Some(0) => {}
        Some(5) => return 1,
        _ => return 4,
    }
    let mut ck = Ck::from_env();
    let ms = ck.yget(&machine, b"sources");
    // recommended_items: each source's kit.yaml recommended.<kind>s, kind:name, once
    let mut rec: Vec<B> = Vec::new();
    let Ok(dirs) = ck.src_dirs() else { return 4 };
    for d in dirs {
        for kd in ["rule", "skill", "mcp", "plugin"] {
            for x in ck.yget(&cat(&[&d, b"/kit.yaml"]), format!("recommended.{kd}s").as_bytes()) {
                let i = cat(&[kd.as_bytes(), b":", &x]);
                if !x.is_empty() && i.iter().any(|c| !b" \t".contains(c)) && !rec.contains(&i) {
                    rec.push(i);
                }
            }
        }
    }
    if !ck.err.is_empty() {
        return 4; // (yaml.awk's words: bash's, said where it reads them)
    }
    if !crate::sync_src::write_machine(&conf, &machine, &ms, &rec, &[], b"", b"") {
        return die(false, "error", &cat(&["沒辦法寫 ".as_bytes(), &machine]));
    }
    say(false, &cat(&["kit：設定好 ".as_bytes(), ms.len().to_string().as_bytes(), " 個來源".as_bytes()]));
    if let Err(c) = parts.apply_claude() {
        return c;
    }
    let Ok(avail) = Ck::from_env().available() else { return 4 };
    if avail.iter().any(|i| odd_word(i)) {
        return 4;
    }
    crate::sync_tail::seen_all(&State::from_conf(&k.conf), &avail);
    say(false, "kit：完成。打  kit list  看有哪些".as_bytes());
    0
}

/// has_creds : an http(s) URL with user[:password]@ before its first /
fn has_creds(s: &[u8]) -> bool {
    let l = s.to_ascii_lowercase();
    let Some(r) = l.strip_prefix(b"http://").or_else(|| l.strip_prefix(b"https://")) else { return false };
    let h = &r[..r.iter().position(|&c| c == b'/').unwrap_or(r.len())];
    h.contains(&b'@')
}
