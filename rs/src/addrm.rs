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
pub(crate) fn say(json: bool, m: &[u8]) {
    if env("QUIET").is_empty() {
        put(json, &cat(&[m, b"\n"]));
    }
}
/// die, die_c : "kit: M" on stderr, --json: {"error": …} on stdout; exit 1
pub(crate) fn die(json: bool, code: &str, m: &[u8]) -> i32 {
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
pub(crate) struct Lock(Option<PathBuf>);
impl Drop for Lock {
    fn drop(&mut self) {
        if let Some(l) = self.0.take() {
            crate::agents::let_go(&l);
        }
    }
}
pub(crate) fn lock(json: bool) -> Result<Lock, i32> {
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
/// a part's end: 0 done; 5: it stopped kit (said why, as bash's die: rs_sync's exit 1); else bash does it all again (4)
fn done(o: std::process::Output) -> Result<B, i32> {
    match o.status.code() {
        Some(0) => Ok(o.stdout),
        Some(5) => Err(1),
        _ => Err(4),
    }
}
pub(crate) struct Parts {
    /// --json: their stdout to stderr (json_mode's fd 1)
    pub json: bool,
    /// what unix/kit's rs_sync gives each part besides (kit sync's ALL, ONLY, FORCE)
    pub vars: Vec<(&'static str, B)>,
}
impl Parts {
    /// one part; IN: its stdin (bash's <<< "$x": x and a new line), else this one's; CAP: its stdout taken ($(…)); Err: not done (4)
    pub(crate) fn run(&self, a: &[&[u8]], envs: &[(&str, &[u8])], input: Option<&[u8]>, cap: bool) -> Result<B, i32> {
        let me = std::env::current_exe().map_err(|_| 4)?;
        let mut c = Command::new(me);
        c.args(a.iter().map(|x| os(x))).env("FORCE", "").env_remove("KIT_RS_LF");
        for (k, v) in &self.vars {
            c.env(k, os(v));
        }
        for (k, v) in envs {
            c.env(k, os(v));
        }
        if input.is_some() {
            c.stdin(Stdio::piped());
        }
        if cap {
            c.stdout(Stdio::piped()).env("KIT_RS_LF", "1");
        } else if self.json {
            c.stdout(crate::os::stderr_stdio().map_err(|_| 4)?);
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
            return done(o);
        }
        done(ch.wait_with_output().map_err(|_| 4)?)
    }
    /// apply_claude : the account's rules, skills, MCP, Codex's and omp's, the hooks, plugins, what kit turns off,
    /// settings.json, the version record, in bash's order
    pub fn apply_claude(&self) -> Result<(), i32> {
        let p = Paths::from_env();
        let want = chomp(self.run(&[b"sync-want"], &[], None, true)?);
        let pick = |k: &[u8]| -> B { want.split(|&c| c == b'\n').filter_map(|l| l.strip_prefix(k)).collect::<Vec<_>>().join(&b'\n') };
        let (skills, mcps, plugins) = (pick(b"skill:"), pick(b"mcp:"), pick(b"plugin:"));
        self.run(&[b"sync-rules"], &[], Some(&want), false)?;
        self.run(&[b"sync-skills", &crate::sh::join(&p.claude_dir, b"skills"), b"skill"], &[], Some(&skills), false)?;
        self.run(&[b"sync-claude-mcp"], &[], Some(&mcps), false)?;
        if p.has_codex() || p.has_omp() {
            self.run(&[b"sync-skills", &crate::sh::join(&p.home, b".agents/skills"), b"skill.agents"], &[], Some(&skills), false)?;
        }
        if p.has_omp() {
            self.run(&[b"sync-mcp-json", &crate::sh::join(&p.omp_dir, b"mcp.json"), b"mcp.omp"], &[], Some(&mcps), false)?;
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
/// $(cd D && pwd): D's logical path (cd -L); Some(None): cd fails; None: one bash's pwd gives its own way (a link on the way,
/// kept in the logical path; a // at the start)
fn cd_pwd(d: &[u8]) -> Option<Option<B>> {
    if !is_dir(d) {
        return Some(None);
    }
    if d.starts_with(b"//") {
        return None;
    }
    let full = if d.starts_with(b"/") { d.to_vec() } else { cat(&[&crate::sh::pwd(), b"/", d]) };
    let mut v: Vec<&[u8]> = Vec::new();
    for x in full.split(|&c| c == b'/') {
        match x {
            b"" | b"." => {}
            b".." => {
                v.pop();
            }
            _ => v.push(x),
        }
    }
    let l = cat(&[b"/", &v.join(&b'/')]);
    let ph = std::fs::canonicalize(crate::sh::p(d)).ok()?;
    (crate::sh::pb(&ph) == l).then_some(Some(l))
}
/// Windows: SIGNERS' folder resolved (real_dir), its file name kept; None: no such folder
fn win_signers(sg: &[u8]) -> Option<B> {
    let sp = crate::sh::p(sg);
    let d = sp.parent().map(crate::sh::pb).filter(|d| !d.is_empty()).unwrap_or(b".".to_vec());
    Some(crate::sh::join(&real_dir(&d)?, &crate::sh::pb(std::path::Path::new(sp.file_name()?))))
}
/// dirname P, basename P
fn dir_base(x: &[u8]) -> (B, B) {
    let t = &x[..x.iter().rposition(|&c| c != b'/').map_or(0, |i| i + 1)];
    if t.is_empty() {
        return (b"/".to_vec(), b"/".to_vec());
    }
    let (d, b) = match t.iter().rposition(|&c| c == b'/') {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => return (b".".to_vec(), t.to_vec()),
    };
    let d = &d[..d.iter().rposition(|&c| c != b'/').map_or(0, |i| i + 1)];
    (if d.is_empty() { b"/".to_vec() } else { d.to_vec() }, b.to_vec())
}
/// kit init SOURCE... [--approvals REPO --signers FILE] : 0, 1 (said), 3 (bash's: a name bash reads its own way), 4 (bash again)
pub fn init_main(a: &[B]) -> i32 {
    if !cfg!(windows) && (a.iter().any(|x| x == b"-" || x.contains(&b'\n')) || !env("CDPATH").is_empty()) {
        return fallback("init-odd"); // (cd - , a source of two lines, CDPATH's cd: bash's own way)
    }
    // the words as bash's loop takes them (--approvals --signers: the second its value); its die after the lock
    let (mut ap, mut sg, mut args, mut bad): (B, B, Vec<B>, Option<&str>) = (B::new(), B::new(), Vec::new(), None);
    let mut i = 0;
    while i < a.len() {
        if a[i] == b"--approvals" || a[i] == b"--signers" {
            let v = a.get(i + 1).cloned().unwrap_or_default();
            let isap = a[i] == b"--approvals";
            if isap { ap = v } else { sg = v }
            if i + 1 >= a.len() {
                bad = Some(if isap { "--approvals 後面要接核准紀錄的 repo" } else { "--signers 後面要接 allowed_signers 檔" });
                break;
            }
            i += 2;
        } else {
            args.push(a[i].clone());
            i += 1;
        }
    }
    // (M_SIGNERS=$(cd "$(dirname F)" 2>/dev/null && printf …) || die; M_APPROVALS=$(cd R && pwd) || die: cd's own words, bash's)
    let both = bad.is_none() && !args.is_empty() && !ap.is_empty() && !sg.is_empty();
    // (Windows, kit.ps1's: the signers file's folder resolved, its name kept; a local approvals repo resolved; one not found: said, refused)
    let sgp = if !both { None } else if cfg!(windows) { win_signers(&sg) } else { let (d, b) = dir_base(&sg); match cd_pwd(&d) { None => return fallback("init-odd"), Some(x) => x.map(|l| cat(&[&l, b"/", &b])) } };
    let app = if !both || sgp.is_none() || is_url(&ap) { None } else if cfg!(windows) {
        match real_dir(&ap) { Some(d) => Some(d), None => return die(false, "error", &cat(&["找不到 ".as_bytes(), &ap])) }
    } else { match cd_pwd(&ap) { Some(Some(l)) => Some(l), _ => return fallback("init-odd") } };
    let _l = match lock(false) {
        Ok(l) => l,
        Err(c) => return c,
    };
    if let Some(m) = bad {
        return die(false, "error", m.as_bytes());
    }
    if args.is_empty() {
        return die(false, "error", "用法：kit init <網址或資料夾> [更多來源...] [--approvals <repo> --signers <檔>]".as_bytes());
    }
    if !ap.is_empty() || !sg.is_empty() {
        if ap.is_empty() || sg.is_empty() {
            return die(false, "error", "--approvals 和 --signers 要一起給".as_bytes());
        }
        let Some(x) = sgp else { return die(false, "error", &cat(&["找不到 ".as_bytes(), if cfg!(windows) { &sg[..] } else { &b""[..] }])) }; // (M_SIGNERS empty by then; kit.ps1 names it)
        sg = x;
        if let Some(x) = app {
            ap = x;
        }
    }
    let mut srcs: Vec<B> = Vec::new();
    for s in &args {
        if has_creds(s) {
            return die(false, "error", &cat(&["網址裡有帳號或 token（".as_bytes(), &crate::sync_src::url_safe(s), "）：不要把密碼放進網址，先用 git clone 登入一次（Git 的認證管理會記住），再用不含帳號的網址".as_bytes()]));
        }
        let s = if is_url(s) { s.clone() } else {
            match real_dir(s) {
                Some(d) => d,
                None => return die(false, "error", &cat(&["找不到資料夾：".as_bytes(), if cfg!(windows) { s } else { b"" }])), // (bash's s=$(real_dir "$s") || die …$s: s empty by then; kit.ps1 names it)
            }
        };
        srcs.push(s);
    }
    let k = crate::Kit::from_env();
    let conf = crate::sh::pb(&k.conf);
    let machine = crate::sh::join(&conf, b"machine.yaml");
    if !crate::sync_src::write_machine(&conf, &machine, &srcs, &[], &[], &ap, &sg) {
        return die(false, "error", &cat(&["沒辦法寫 ".as_bytes(), &machine]));
    }
    let ks = { let x = env("AGENTKIT_SOURCES"); if x.is_empty() { crate::sh::join(&env("HOME"), b"agentkit") } else { x } };
    let parts = Parts { json: false, vars: Vec::new() };
    // rs_fetch: 0 done; 5: it stopped kit (said); else bash's (the whole of kit init again)
    let me = match std::env::current_exe() { Ok(m) => m, Err(_) => return 4 };
    let f = Command::new(me).arg("sync-fetch").env("KIT_INIT", "1").env("JSON_OUT", "").env("KIT_RS_SRC", os(&ks)).env("KIT_RS_MACHINE", os(&machine))
        .env("KIT_RS_APPROVALS", os(&ap)).env("KIT_RS_SIGNERS", os(&sg)).status();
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
            for x in ck.yget(&crate::sh::join(&d, b"kit.yaml"), format!("recommended.{kd}s").as_bytes()) {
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
    if !crate::sync_src::write_machine(&conf, &machine, &ms, &rec, &[], &ap, &sg) {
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

/// has_creds : a URL with user[:password]@ before its first / (http, https), or user:password@ (ssh://git@ and the like are fine)
fn has_creds(s: &[u8]) -> bool {
    let Some(k) = s.windows(3).position(|w| w == b"://") else { return false };
    if !(s[0].is_ascii_alphabetic() && s[..k].iter().all(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c))) {
        return false;
    }
    let r = &s[k + 3..];
    let h = &r[..r.iter().position(|&c| c == b'/').unwrap_or(r.len())];
    let Some(at) = h.iter().rposition(|&c| c == b'@') else { return false };
    let sc = s[..k].to_ascii_lowercase();
    sc == b"http" || sc == b"https" || h[..at].contains(&b':')
}

// ---------- kit add, kit rm (unix/kit's cmd_add_rm, dir_add_rm, then tell_after) ----------
const KINDS: [&[u8]; 4] = [b"rule", b"skill", b"mcp", b"plugin"];

fn is_dir(p: &[u8]) -> bool {
    crate::sh::p(p).is_dir()
}
fn has_line(v: &[B], x: &[u8]) -> bool {
    v.iter().any(|l| l == x)
}
/// awk 'NF && !seen[$0]++'
fn uniq_nf(v: Vec<B>) -> Vec<B> {
    let mut o: Vec<B> = Vec::new();
    for x in v {
        if x.iter().any(|c| !b" \t".contains(c)) && !o.contains(&x) {
            o.push(x);
        }
    }
    o
}
/// T made new (O_EXCL: one there already, a link too, is not written through) with DATA
fn put_new(t: &[u8], data: &[u8]) -> bool {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(crate::sh::p(t)).and_then(|mut f| f.write_all(data)).is_ok()
}
/// a file's bytes, or none (to put back as it was)
fn keep(f: &[u8]) -> (B, Option<B>) {
    (f.to_vec(), std::fs::read(crate::sh::p(f)).ok())
}
fn put_back(k: &[(B, Option<B>)]) {
    // (Windows: no bash to do it again; what kit add|rm wrote stays, as bash's and kit.ps1's own do when a part of kit sync
    // stops: the next kit sync does the rest)
    if cfg!(windows) {
        return;
    }
    for (f, d) in k {
        match d {
            Some(d) => {
                let _ = std::fs::write(crate::sh::p(f), d);
            }
            None => {
                let _ = std::fs::remove_file(crate::sh::p(f));
            }
        }
    }
}
/// home_real
pub(crate) fn home_real() -> B {
    let h = env("HOME");
    real_dir(&h).unwrap_or(h)
}
/// dir_root DIR : the nearest folder at or above it with .agentkit (below the home), else DIR; None: cd fails
pub(crate) fn dir_root(d: &[u8]) -> Option<B> {
    let h = home_real();
    let d = real_dir(d)?;
    if cfg!(windows) {
        // (kit.ps1's Dir-Root: Split-Path -Parent up to the drive's top; -ne: case not minded)
        let mut a = crate::sh::p(&d);
        while a.parent().is_some() && !crate::sh::pb(&a).eq_ignore_ascii_case(&h) {
            if a.join(".agentkit").is_file() {
                return Some(crate::sh::pb(&a));
            }
            a = a.parent().unwrap_or(&a).to_path_buf();
        }
        return Some(d);
    }
    let mut a = d.clone();
    while a != b"/" && a != h {
        if crate::check::is_file(&crate::sh::join(&a, b".agentkit")) {
            return Some(a);
        }
        a = match a.iter().rposition(|&c| c == b'/') {
            Some(0) => b"/".to_vec(),
            Some(i) => a[..i].to_vec(),
            None => b".".to_vec(),
        };
    }
    Some(d)
}
/// dir_why_not DIR
pub(crate) fn dir_why_not(d: &[u8]) -> &'static str {
    let h = home_real();
    if cfg!(windows) {
        // (kit.ps1's Dir-WhyNot: Is-RootDir, -eq and StartsWith with case not minded)
        let root = crate::sh::p(d).parent().is_none_or(|p| p.as_os_str().is_empty());
        if root || d.eq_ignore_ascii_case(&h) {
            return "這是家目錄（或根目錄）：放在這裡等於整個帳號，請用「加到整個帳號」，或換一個資料夾";
        }
        let mut t = d.to_vec();
        while t.last().is_some_and(|c| *c == b'\\' || *c == b'/') {
            t.pop();
        }
        t.push(b'\\');
        if h.len() >= t.len() && h[..t.len()].eq_ignore_ascii_case(&t) {
            return "家目錄在這個資料夾裡面：放在這裡等於整個帳號，請換一個資料夾";
        }
        return "";
    }
    if d == b"/" || d == h {
        return "這是家目錄（或根目錄）：放在這裡等於整個帳號，請用「加到整個帳號」，或換一個資料夾";
    }
    if h.starts_with(&cat(&[d, b"/"])) {
        return "家目錄在這個資料夾裡面：放在這裡等於整個帳號，請換一個資料夾";
    }
    ""
}

/// kit add|rm|remove ARGS : 0, 1 (said), 3 (bash's, nothing written or said), 4 (bash again, as it was)
pub fn add_rm_main(cmd: &[u8], raw: &[B]) -> i32 {
    let verb: &[u8] = if cmd == b"add" { b"add" } else { b"rm" };
    // json_mode; --json, --no-tell out (tell_after's)
    let json = raw.iter().any(|x| x == b"--json");
    let no_tell = raw.iter().any(|x| x == b"--no-tell");
    let a: Vec<B> = raw.iter().filter(|x| *x != b"--json" && *x != b"--no-tell").cloned().collect();
    crate::sh::json_out(json);
    // ---- what bash reads its own way: before anything is written or said
    let odd = || fallback("addrm-odd");
    if a.iter().any(|x| x.contains(&b'\n')) {
        return odd();
    }
    let conf = crate::sh::pb(&crate::Kit::from_env().conf);
    let store = crate::sh::join(&conf, b"store");
    let mut gone: Vec<B> = Vec::new(); // kit add rule|mcp NAME: kit's copy of it goes first (rm -f "$STORE_DIR/rules/NAME".*)
    if verb == b"add" && a.len() >= 2 && (a[0] == b"rule" || a[0] == b"mcp") {
        let sd = cat(&[&store, b"/", if a[0] == b"rule" { b"rules" } else { b"mcp" }]);
        let names: Vec<B> = std::fs::read_dir(crate::sh::p(&sd)).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).collect()).unwrap_or_default();
        for x in &a[1..] {
            if x.starts_with(b"--") {
                continue;
            }
            // (a name that reaches out of kit's store: rm -f would take files elsewhere)
            if x.is_empty() || x.contains(&b'/') || x.contains(&b'\\') || x.windows(2).any(|w| w == b"..") {
                return die(json, "bad_name", &cat(&["名字不能是空的，也不能有 /、\\ 或 ..：".as_bytes(), x]));
            }
            let pre = cat(&[x, b"."]);
            for n in names.iter().filter(|n| n.starts_with(&pre)) {
                let f = cat(&[&sd, b"/", n]);
                if std::fs::symlink_metadata(crate::sh::p(&f)).is_ok_and(|m| m.is_dir()) {
                    return odd(); // (rm's own words)
                }
                gone.push(f);
            }
        }
    }
    let (dir, tab, rest): (Option<&B>, Option<&B>, &[B]) = match a.first().map(|x| x.as_slice()) {
        Some(b"--dir") if a.len() >= 2 => (Some(&a[1]), None, &a[2..]),
        Some(b"--tab") if a.len() >= 2 => (None, Some(&a[1]), &a[2..]),
        _ => (None, None, &a[..]),
    };
    let tab = tab.filter(|t| !t.is_empty()); // (--tab "": the account's, as bash's -z "$dir$tab")
    if !env("TELL_TIER").is_empty() {
        return odd(); // (tell_send's tiers: bash's)
    }
    if let Some(k) = rest.first() {
        if !KINDS.contains(&k.as_slice()) && k.iter().any(|c| b" \t*?[\\".contains(c)) {
            return odd(); // (case " rule skill mcp plugin " in *" $k "*)
        }
    }
    let mut ck = Ck::from_env();
    let machine = crate::sh::join(&conf, b"machine.yaml");
    if crate::check::is_file(&machine) && (ck.src_dirs().is_err() || ck.wanted().is_err() || !ck.err.is_empty()) {
        if cfg!(windows) {
            let _ = std::io::Write::write_all(&mut std::io::stderr().lock(), &ck.err); // (no bash to say it: the yaml's error, then why it stops)
        }
        return odd();
    }
    // (--tab: what tab_add_rm reads its own way: a name awk compares as a number, a folder dir_items would). The tab's folder:
    // none kept (no folder below it, only the account's), one not a whole path (tab.tsv written wrong: said, nothing written) (Windows: none of it, no awk or cd)
    if let (false, Some(id), Some(n)) = (cfg!(windows), tab, rest.get(1)) {
        if std::str::from_utf8(n).ok().and_then(|x| x.trim().parse::<f64>().ok()).is_some() {
            return odd();
        }
        if let Some(d) = std::fs::read(crate::sh::p(&cat(&[&conf, b"/tabs/", id, b"/tab.tsv"]))).ok().filter(|_| verb == b"add") {
            let td = tab_get(&d, b"dir");
            match if td.is_empty() { Some(B::new()) } else { crate::agents::tab_folder(&td) } {
                None => return die(json, "error", &cat(&["分頁 ".as_bytes(), id, " 記的資料夾不是完整路徑：".as_bytes(), &td, "（tab.tsv 寫壞了？）；kit 不知道它開在哪，這次沒加".as_bytes()])),
                Some(fo) if !fo.is_empty() && crate::agents::dir_items(&mut ck, &crate::sh::p(&conf), &fo).is_none() => return odd(),
                _ => {}
            }
            if !ck.err.is_empty() {
                return odd();
            }
        }
    }
    let mut root: Option<B> = None;
    if let Some(d) = dir.filter(|d| !d.is_empty()) {
        if !env("CDPATH").is_empty() || d.as_slice() == b"-" {
            return odd();
        }
        if is_dir(d) {
            root = dir_root(d);
            if let Some(r) = &root {
                // (kit place's folder: dir_unplace, bash's; Windows: kit-rs.exe's own, dir_add_rm)
                if (!cfg!(windows) && !crate::sync_dirs::dir_mark(r, b"agent").is_empty()) || crate::sync_dirs::dir_items(&mut ck, &conf, r).is_err() {
                    return odd();
                }
            }
        }
    } else if verb == b"rm" {
        for d in crate::sync_dirs::dirs_registered(&conf) {
            if is_dir(&d) && crate::sync_dirs::dir_items(&mut ck, &conf, &d).is_err() {
                return odd();
            }
        }
    }
    let _l = match lock(json) {
        Ok(l) => l,
        Err(c) => return c,
    };
    let before = tell_ver(&conf);
    for f in &gone {
        let _ = std::fs::remove_file(crate::sh::p(f));
    }
    // ---- cmd_add_rm
    if let Some(None) = a.first().filter(|x| *x == b"--dir").map(|_| a.get(1)) {
        return die(json, "error", "--dir 後面要接資料夾".as_bytes());
    }
    if let Some(None) = a.first().filter(|x| *x == b"--tab").map(|_| a.get(1)) {
        return die(json, "usage", "--tab 後面要接分頁".as_bytes());
    }
    let n_ok = rest.len() >= 2 && ((dir.is_none_or(|d| d.is_empty()) && tab.is_none()) || rest.len() == 2);
    if !n_ok {
        return die(json, "usage", &cat(&["用法：kit ".as_bytes(), verb, " [--dir 資料夾 | --tab 分頁] rule|skill|mcp|plugin <名字>（整個帳號可以一次給好幾個名字）".as_bytes()]));
    }
    if !crate::check::is_file(&machine) {
        return die(json, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let k = &rest[0];
    let names = &rest[1..];
    if !KINDS.contains(&k.as_slice()) {
        return die(json, "error", "種類只能是 rule、skill、mcp、plugin".as_bytes());
    }
    let parts = Parts { json, vars: Vec::new() };
    let c = match (dir.filter(|d| !d.is_empty()), tab) {
        (Some(d), _) => dir_add_rm(json, &parts, verb, d, root, k, &names[0]),
        (None, Some(id)) => tab_add_rm(json, &mut ck, verb, &conf, id, k, &names[0]),
        (None, None) => acct_add_rm(json, &parts, &mut ck, verb, &conf, &machine, k, names),
    };
    if c != 0 {
        return c;
    }
    tell_after(json, !no_tell, verb, &conf, &before);
    0
}

/// the account's: machine.yaml's added and removed, then kit sync's apply_claude
#[allow(clippy::too_many_arguments)]
fn acct_add_rm(json: bool, parts: &Parts, ck: &mut Ck, verb: &[u8], conf: &[u8], machine: &[u8], k: &[u8], names: &[B]) -> i32 {
    let Ok(acct) = ck.wanted() else { return 4 };
    for n in names {
        let i = cat(&[k, b":", n]);
        if verb == b"rm" && has_line(&acct, &i) {
            continue;
        }
        if verb == b"rm" {
            let mut ds: Vec<B> = Vec::new();
            for d in crate::sync_dirs::dirs_registered(conf) {
                if is_dir(&d) && crate::sync_dirs::dir_items(ck, conf, &d).is_ok_and(|v| has_line(&v, &i)) {
                    ds.push(d);
                }
            }
            if !ds.is_empty() {
                return die(json, "error", &cat(&["整個帳號沒有 ".as_bytes(), &i, "，是這些資料夾的清單有：".as_bytes(), &ds.join(&b' '), "。要拿掉打 kit rm --dir <資料夾> ".as_bytes(), k, b" ", n]));
            }
        }
        if !matches!(ck.find_item(k, n), Ok(Some(_))) {
            return die(json, "error", &cat(&["找不到 ".as_bytes(), &i, "（打 kit list 看有哪些）".as_bytes()]));
        }
    }
    if verb == b"rm" {
        let Ok(req) = ck.required_items() else { return 4 };
        for n in names {
            let i = cat(&[k, b":", n]);
            if has_line(&req, &i) {
                return die(json, "error", &cat(&[&i, " 是團隊必備，拿不掉".as_bytes()]));
            }
        }
    }
    let ap = chomp(ck.yget(machine, b"approvals").join(&b'\n'));
    if crate::sync_files::approvals_broken(machine, &ap) {
        return die(json, "error", crate::sync_files::APPROVALS_BROKEN_W.as_bytes());
    }
    let mut added = ck.yget(machine, b"added");
    let mut removed = ck.yget(machine, b"removed");
    for n in names {
        let i = cat(&[k, b":", n]);
        if verb == b"add" {
            added.push(i.clone());
            added = uniq_nf(added);
            removed.retain(|x| *x != i);
        } else {
            added.retain(|x| *x != i);
            removed.push(i.clone());
            removed = uniq_nf(removed);
        }
    }
    let ms = ck.yget(machine, b"sources");
    let sg = chomp(ck.yget(machine, b"signers").join(&b'\n'));
    let was = [keep(machine)];
    if !crate::sync_src::write_machine(conf, machine, &ms, &added, &removed, &ap, &sg) {
        return die(json, "error", &cat(&["沒辦法寫 ".as_bytes(), machine]));
    }
    if let Err(c) = parts.apply_claude() {
        put_back(&was);
        return c;
    }
    0
}

/// tab_get TAB.TSV KEY : its first KEY line's value (awk -F'\t' '$1 == k { print $2; exit }')
fn tab_get(d: &[u8], k: &[u8]) -> B {
    crate::sh::lines(d).find_map(|l| {
        let mut f = l.split(|&c| c == b'\t');
        (f.next() == Some(k)).then(|| f.next().unwrap_or(b"").to_vec())
    }).unwrap_or_default()
}
/// tab_copy TABDIR KIND NAME : this machine's copy of it into the tab; false: no source has it (kit.ps1's Tab-Copy on Windows)
pub(crate) fn tab_copy(ck: &mut Ck, conf: &std::path::Path, t: &[u8], k: &[u8], n: &[u8]) -> bool {
    use crate::sh::{join, p};
    let Ok(Some(pi)) = ck.find_item(k, n) else { return false };
    let cp = |a: &[u8], b: &[u8]| if cfg!(unix) { let _ = Command::new("cp").arg(p(a)).arg(p(b)).stdin(std::process::Stdio::null()).status(); } else { let _ = std::fs::copy(p(a), p(b)); };
    let up = |x: &[u8]| p(x).parent().map(crate::sh::pb).unwrap_or(b".".to_vec());
    match k {
        b"skill" => {
            let sk = join(t, b".claude/skills");
            let _ = std::fs::create_dir_all(p(&sk));
            let dst = join(&sk, n);
            crate::os::rm_rf(&p(&dst));
            crate::os::rm_rf(&p(&join(&join(t, b"hidden"), n)));
            crate::os::cp_r(&p(&up(&pi)), &p(&dst));
            crate::os::drop_caches(&p(&dst));
            crate::sync_skills::link_deps(conf, n, &p(&dst));
        }
        b"rule" => {
            let _ = std::fs::create_dir_all(p(&join(t, b"rules")));
            cp(&pi, &join(&join(t, b"rules"), &cat(&[n, b".md"])));
        }
        b"mcp" => {
            let md = join(t, b"mcp");
            let _ = std::fs::create_dir_all(p(&md));
            let pre = cat(&[n, b"."]);
            if let Ok(rd) = std::fs::read_dir(p(&md)) {
                for e in rd.flatten() {
                    if e.file_name().as_encoded_bytes().starts_with(&pre) && !e.file_type().is_ok_and(|t| t.is_dir()) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            let b = crate::sh::pb(std::path::Path::new(p(&pi).file_name().unwrap_or_default()));
            cp(&pi, &join(&md, &b));
        }
        _ => {
            let _ = std::fs::create_dir_all(p(&join(t, b"plugins")));
            let dst = join(&join(t, b"plugins"), n);
            crate::os::rm_rf(&p(&dst));
            crate::os::cp_r(&p(&up(&up(&pi))), &p(&dst));
        }
    }
    true
}
/// tab_add_rm add|rm ID KIND NAME : only that tab has it, or no longer (its copies in $KIT_CONF/tabs/ID, tab.tsv's item lines)
fn tab_add_rm(json: bool, ck: &mut Ck, verb: &[u8], conf: &[u8], id: &[u8], k: &[u8], n: &[u8]) -> i32 {
    // tab_ok, in_name
    if id[0] == b'.' || id[0] == b'-' || id.iter().any(|c| !(c.is_ascii_alphanumeric() || b"._-".contains(c))) {
        return die(json, "usage", &cat(&["分頁名稱只能有英文字母、數字、. _ -（不能用 . 或 - 開頭）：".as_bytes(), id]));
    }
    if id.len() > 64 {
        return die(json, "usage", &cat(&["分頁名稱太長（最多 64 個字）：".as_bytes(), id]));
    }
    if n.is_empty() || n.contains(&b'/') || n.contains(&b'\\') || n.windows(2).any(|w| w == b"..") {
        return die(json, "bad_name", &cat(&["名字不能是空的，也不能有 /、\\ 或 ..：".as_bytes(), n]));
    }
    let t = crate::sh::join(&crate::sh::join(conf, b"tabs"), id);
    if std::fs::symlink_metadata(crate::sh::p(&t)).is_ok_and(|m| m.file_type().is_symlink()) {
        return die(json, "error", &cat(&["分頁資料夾 ".as_bytes(), &t, " 是連結，kit 不動它".as_bytes()]));
    }
    let tf = crate::sh::join(&t, b"tab.tsv");
    let Some(d) = crate::check::is_file(&tf).then(|| std::fs::read(crate::sh::p(&tf)).unwrap_or_default()) else {
        return die(json, "no_tab", &cat(&["沒有分頁 ".as_bytes(), id, "（kit open --tab 開過、還沒清掉的才有）".as_bytes()]));
    };
    let tool = tab_get(&d, b"tool");
    let i = cat(&[k, b":", n]);
    let when: &str = if tool == b"claude" && k == b"skill" { "；開著的 Claude 自己會讀到" } else { "；重開這個分頁的 agent 才會換" };
    let has = crate::sh::lines(&d).any(|l| {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        f[0] == b"item" && f.get(1).copied().unwrap_or(b"") == k && f.get(2).copied().unwrap_or(b"") == n
    });
    // tab_item TAB KIND NAME [FROM]: its item line taken out, FROM's added at the end (awk, then mv)
    let item = |from: &[u8]| -> bool {
        let mut o = B::new();
        if !d.is_empty() {
            for l in d.strip_suffix(b"\n").unwrap_or(&d).split(|&c| c == b'\n') {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                if f[0] == b"item" && f.get(1).copied().unwrap_or(b"") == k && f.get(2).copied().unwrap_or(b"") == n {
                    continue;
                }
                o.extend_from_slice(&cat(&[l, b"\n"]));
            }
        }
        if !from.is_empty() {
            o.extend_from_slice(&cat(&[b"item\t", k, b"\t", n, b"\t", from, b"\n"]));
        }
        let tmp = crate::sh::p(&cat(&[&tf, b".", std::process::id().to_string().as_bytes()]));
        std::fs::write(&tmp, &o).is_ok() && std::fs::rename(&tmp, crate::sh::p(&tf)).is_ok()
    };
    if verb == b"add" {
        if !matches!(ck.find_item(k, n), Ok(Some(_))) {
            return die(json, "not_found", &cat(&["找不到 ".as_bytes(), &i, "（打 kit list 看有哪些）".as_bytes()]));
        }
        if has {
            say(json, &cat(&["kit：分頁 ".as_bytes(), id, " 已經有 ".as_bytes(), &i]));
            return 0;
        }
        // tab_below: the account has it, or the folder the tab ran in
        let Ok(acct) = ck.wanted() else { return 4 };
        if has_line(&acct, &i) {
            return die(json, "below", &cat(&["整個帳號已經有 ".as_bytes(), &i, "：這個分頁本來就讀得到".as_bytes()]));
        }
        let fo = if cfg!(windows) {
            // (kit.ps1's Tab-Folder: Dir-Root of the folder the tab ran in, when it has its own .agentkit)
            let td = tab_get(&d, b"dir");
            dir_root(&td).filter(|r| !td.is_empty() && is_dir(&td) && crate::check::is_file(&crate::sh::join(r, b".agentkit"))).unwrap_or_default()
        } else { crate::agents::tab_folder(&tab_get(&d, b"dir")).unwrap_or_default() };
        if !fo.is_empty() && crate::agents::dir_items(ck, &crate::sh::p(conf), &fo).is_some_and(|v| has_line(&v, &i)) {
            return die(json, "below", &cat(&[&fo, " 已經有 ".as_bytes(), &i, "：開在那裡的分頁本來就讀得到".as_bytes()]));
        }
        if !tab_copy(ck, &crate::sh::p(conf), &t, k, n) {
            return die(json, "error", &cat(&["沒辦法把 ".as_bytes(), &i, " 放進分頁 ".as_bytes(), id]));
        }
        item(b"tab");
        say(json, &cat(&["kit：".as_bytes(), &i, " 加到分頁 ".as_bytes(), id, "（只有這個分頁有）".as_bytes(), when.as_bytes()]));
        if k == b"plugin" && tool == b"codex" {
            say(json, &cat(&["     Codex 只能整個帳號裝外掛：這個分頁的 Codex 讀不到 ".as_bytes(), n]));
        }
    } else {
        if !has {
            return die(json, "not_found", &cat(&["分頁 ".as_bytes(), id, " 沒有 ".as_bytes(), &i]));
        }
        item(b"");
        // tab_uncopy
        for x in [&b".claude/skills"[..], b"hidden", b"plugins"] {
            crate::os::rm_rf(&crate::sh::p(&crate::sh::join(&crate::sh::join(&t, x), n)));
        }
        let _ = std::fs::remove_file(crate::sh::p(&crate::sh::join(&crate::sh::join(&t, b"rules"), &cat(&[n, b".md"]))));
        let pre = cat(&[n, b"."]);
        if let Ok(r) = std::fs::read_dir(crate::sh::p(&crate::sh::join(&t, b"mcp"))) {
            for e in r.flatten().filter(|e| e.file_name().as_encoded_bytes().starts_with(&pre) && !e.file_type().is_ok_and(|x| x.is_dir())) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        say(json, &cat(&["kit：".as_bytes(), &i, " 從分頁 ".as_bytes(), id, " 拿掉了".as_bytes(), when.as_bytes()]));
    }
    0
}
/// dir_add_rm : only that folder (and below it) gets it, or no longer
#[allow(clippy::too_many_arguments)]
fn dir_add_rm(json: bool, parts: &Parts, verb: &[u8], d: &[u8], root: Option<B>, k: &[u8], n: &[u8]) -> i32 {
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let i = cat(&[k, b":", n]);
    if !is_dir(d) {
        return die(json, "error", &cat(&["找不到資料夾 ".as_bytes(), d]));
    }
    let Some(root) = root else { return die(json, "error", &cat(&["找不到資料夾 ".as_bytes(), d])) };
    let why = dir_why_not(&root);
    if !why.is_empty() {
        return die(json, "error", &cat(&[&root, "：".as_bytes(), why.as_bytes()]));
    }
    let af = crate::sh::join(&root, b".agentkit");
    if crate::sync_dirs::odd_file(&af) {
        return die(json, "error", &cat(&[&af, " 不是一般的檔案（連結或資料夾），kit 不動它".as_bytes()]));
    }
    if let Some(m) = crate::sync_dirs::links_out(&root) {
        return die(json, "error", &m);
    }
    if cfg!(windows) {
        let Ok(want) = crate::sync_dirs::dir_items(&mut ck, &p.conf, &root) else { return 4 };
        crate::sync_dirs::unplace(&p.conf, &State::from_conf(&crate::sh::p(&p.conf)), &root, &want);
    }
    let Ok(mut items) = crate::sync_dirs::dir_items(&mut ck, &p.conf, &root) else { return 4 };
    if verb == b"add" {
        if !matches!(ck.find_item(k, n), Ok(Some(_))) {
            return die(json, "error", &cat(&["找不到 ".as_bytes(), &i, "（打 kit list 看有哪些）".as_bytes()]));
        }
        if has_line(&items, &i) {
            say(json, &cat(&["kit：".as_bytes(), &root, " 已經有 ".as_bytes(), &i]));
            return 0;
        }
        items.push(i.clone());
    } else {
        if !has_line(&items, &i) {
            return die(json, "error", &cat(&[&root, " 沒有加 ".as_bytes(), &i, "（這個資料夾自己加的才拿得掉）".as_bytes()]));
        }
        items.retain(|x| *x != i);
    }
    let dl = crate::sh::join(&p.conf, b"dirs");
    let was = [keep(&af), keep(&dl)];
    // dir_write: the folder's .agentkit (gone when nothing is left)
    if items.is_empty() {
        let _ = std::fs::remove_file(crate::sh::p(&af));
    } else {
        let head = "# kit：這個資料夾自己的規則、skill、MCP、外掛。只有在這裡（含子資料夾）開的 agent 會讀到，整個帳號和別的資料夾不受影響。\n# 用  kit add --dir <資料夾> 種類 名字  /  kit rm --dir …  改。\n";
        // (a new file put in its place: one that turned into a link is not written through)
        let t = cat(&[&af, format!(".rs{}", std::process::id()).as_bytes()]);
        if !(put_new(&t, &cat(&[head.as_bytes(), &items.join(&b'\n'), b"\n"])) && std::fs::rename(crate::sh::p(&t), crate::sh::p(&af)).is_ok()) {
            let _ = std::fs::remove_file(crate::sh::p(&t));
            put_back(&was);
            return 4; // (the shell's own words: bash's)
        }
    }
    // dirs_set: the folders kit keeps up to date (the list gone when empty)
    let _ = std::fs::create_dir_all(crate::sh::p(&p.conf));
    let old = std::fs::read(crate::sh::p(&dl)).unwrap_or_default();
    let mut o: B = crate::sync_files::records(&old).into_iter().filter(|l| *l != root.as_slice()).flat_map(|l| cat(&[l, b"\n"])).collect();
    if !items.is_empty() {
        o.extend_from_slice(&cat(&[&root, b"\n"]));
    }
    let t = cat(&[&dl, format!(".rs{}", std::process::id()).as_bytes()]);
    if o.is_empty() {
        let _ = std::fs::remove_file(crate::sh::p(&dl));
    } else if !(put_new(&t, &o) && std::fs::rename(crate::sh::p(&t), crate::sh::p(&dl)).is_ok()) {
        let _ = std::fs::remove_file(crate::sh::p(&t));
        put_back(&was);
        return 4;
    }
    let r = parts.run(&[b"sync-dir", &root], &[], None, false).map(|_| ()).and_then(|_| if p.has_codex() || k == b"plugin" { parts.apply_claude() } else { parts.ver_record() });
    if let Err(c) = r {
        put_back(&was);
        return c;
    }
    if verb == b"add" {
        say(json, &cat(&["kit：".as_bytes(), &i, " 加到 ".as_bytes(), &root, "（只有在這裡和子資料夾開的 agent 讀得到，開新的才會讀到）".as_bytes()]));
        if k == b"plugin" {
            say(json, &cat(&["     Codex 只能整個帳號裝：在這裡開的 Codex 沒有外掛 ".as_bytes(), n, "（Codex 也要的話：kit add plugin ".as_bytes(), n, "，整個帳號都有）".as_bytes()]));
        }
    } else {
        say(json, &cat(&["kit：".as_bytes(), &i, " 從 ".as_bytes(), &root, " 拿掉了".as_bytes()]));
    }
    0
}

// ---------- tell_after: each open agent here told what the change means for it ----------
/// tell_ver : state.tsv's ver lines (the account's and each folder's), "KIND TAB NAME TAB VALUE"
pub(crate) fn tell_ver(conf: &[u8]) -> Vec<B> {
    let d = std::fs::read(crate::sh::p(&crate::sh::join(conf, b"state.tsv"))).unwrap_or_default();
    let mut o = Vec::new();
    for l in crate::sync_files::records(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"ver" || (f[0].starts_with(b"dir:") && f[0].ends_with(b":ver") && f[0].len() >= 8) {
            o.push(cat(&[f[0], b"\t", f.get(1).copied().unwrap_or(b""), b"\t", f.get(2).copied().unwrap_or(b"")]));
        }
    }
    o
}

/// the rows that changed: (op, tool, kind, name, folder), sorted as LC_ALL=C sort sorts the lines
fn tell_rows(before: &[B], after: &[B]) -> Vec<[B; 5]> {
    let f3 = |l: &B| -> Option<(B, B)> {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        // awk -F'\t' NF < 2: skipped (an empty name field still counts)
        (f.len() >= 2).then(|| (cat(&[f[0], b"\t", f[1]]), f.get(2).copied().unwrap_or(b"").to_vec()))
    };
    let mut b: Vec<(B, B)> = Vec::new();
    for l in before {
        if let Some((k, v)) = f3(l) {
            match b.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 = v,
                None => b.push((k, v)),
            }
        }
    }
    let out = |op: &[u8], k: &[u8]| -> B {
        let (v, tkn) = k.split_at(k.iter().position(|&c| c == b'\t').unwrap_or(k.len()));
        let tkn = tkn.get(1..).unwrap_or(b"");
        let d: &[u8] = if v == b"ver" { b"" } else { v.get(4..v.len().saturating_sub(4)).unwrap_or(b"") };
        let mut t = tkn.splitn(3, |&c| c == b':');
        let (t1, t2) = (t.next().unwrap_or(b""), t.next().unwrap_or(b""));
        let name = tkn.get(t1.len() + t2.len() + 2..).unwrap_or(b"");
        cat(&[op, b"\t", t1, b"\t", t2, b"\t", name, b"\t", d])
    };
    let mut rows: Vec<B> = Vec::new();
    let mut seen: Vec<B> = Vec::new();
    for l in after {
        let Some((k, v)) = f3(l) else { continue };
        seen.push(k.clone());
        match b.iter().find(|x| x.0 == k) {
            None => rows.push(out(b"add", &k)),
            Some(x) if x.1 != v => rows.push(out(b"chg", &k)),
            _ => {}
        }
    }
    for (k, _) in &b {
        if !seen.contains(k) {
            rows.push(out(b"gone", k));
        }
    }
    rows.sort();
    rows.into_iter()
        .map(|r| {
            let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
            [f[0].to_vec(), f[1].to_vec(), f[2].to_vec(), f[3].to_vec(), f[4].to_vec()]
        })
        .collect()
}

/// plugin_hooks PLUGINDIR : it brings hooks (hooks/*.json, or plugin.json's hooks)
pub(crate) fn plugin_hooks(d: &[u8]) -> bool {
    let hd = crate::sh::join(d, b"hooks");
    let any = std::fs::read_dir(crate::sh::p(&hd)).map(|r| r.filter_map(|e| e.ok()).any(|e| e.file_name().as_encoded_bytes().ends_with(b".json") && !e.file_name().as_encoded_bytes().starts_with(b".") && e.path().is_file())).unwrap_or(false);
    any || std::fs::read(crate::sh::p(&crate::sh::join(d, b".claude-plugin/plugin.json"))).ok().and_then(|x| crate::json::Doc::parse(&x).ok()).and_then(|j| j.get(b"hooks", b".")).is_some()
}

fn tool_title(t: &[u8]) -> &'static str {
    match t {
        b"claude" => "Claude Code",
        b"codex" => "Codex",
        _ => "omp",
    }
}

/// list(a, n): joined with 、
fn list(v: &[B]) -> B {
    v.join("、".as_bytes())
}

/// tell_after add|rm (TELL_BEFORE: BEFORE): who is told what, kit pending relaunch or relaunch.tsv; --json: who was told
pub(crate) fn tell_after(json: bool, tell: bool, verb: &[u8], conf: &[u8], before: &[B]) {
    let rows = tell_rows(before, &tell_ver(conf));
    let kc = crate::Kit::from_env();
    let sh = crate::sh::Sh::new(kc.conf.clone());
    let mut ags: Vec<(B, B, B)> = Vec::new();
    let mut fps: Vec<(B, B)> = Vec::new();
    if !rows.is_empty() && tell {
        for t in crate::open::hc_terms(&sh) {
            let [a, tool, _, p, fp, cwd, ..] = t;
            if !p.is_empty() && !crate::hooks::other_user(&p).is_empty() {
                continue; // run as another account (sudo -i): its own kit
            }
            fps.push((a.clone(), fp));
            ags.push((a, tool, cwd));
        }
    }
    let mut js = B::new();
    if !ags.is_empty() {
        let st = State::from_conf(&kc.conf);
        let cm = { let x = st.get(b"claude_mcp", b"account"); if x.is_empty() { b"config".to_vec() } else { x } };
        let mut ck = Ck::from_env();
        // the plugins that bring hooks, where each rule added is (kit's copy, else the source's)
        let mut hooks: Vec<B> = Vec::new();
        let mut rp: Vec<(B, B)> = Vec::new();
        let mut pseen: Vec<&B> = Vec::new();
        for r in rows.iter().filter(|r| r[2] == b"plugin") {
            if pseen.contains(&&r[3]) {
                continue;
            }
            pseen.push(&r[3]);
            if let Ok(Some(x)) = ck.find_item(b"plugin", &r[3]) {
                if plugin_hooks(x.strip_suffix(b"/.claude-plugin/plugin.json").unwrap_or(&x)) {
                    hooks.push(r[3].clone());
                }
            }
        }
        let mut rseen: Vec<&B> = Vec::new();
        for r in rows.iter().filter(|r| r[0] == b"add" && r[2] == b"rule") {
            if rseen.contains(&&r[3]) {
                continue;
            }
            rseen.push(&r[3]);
            let s = cat(&[conf, b"/store/rules/", &r[3], b".md"]);
            let x = if crate::check::is_file(&s) { s } else { ck.find_item(b"rule", &r[3]).ok().flatten().unwrap_or_default() };
            match rp.iter_mut().find(|y| y.0 == r[3]) {
                Some(y) => y.1 = x,
                None => rp.push((r[3].clone(), x)),
            }
        }
        let need = |t: &[u8], k: &[u8], hk: bool| -> &'static str {
            if t == b"omp" && k == b"plugin" && hk {
                "relaunch"
            } else if t == b"claude" && k == b"mcp" && cm == b"plugin" {
                "reload"
            } else if (t == b"claude" && k == b"plugin") || (t == b"omp" && matches!(k, b"skill" | b"plugin" | b"mcp")) {
                "reload"
            } else if (t == b"claude" && matches!(k, b"mcp" | b"rule")) || (t == b"omp" && k == b"rule") || (t == b"codex" && matches!(k, b"plugin" | b"mcp")) {
                "relaunch"
            } else {
                "none"
            }
        };
        let kn = ["規則", "技能", "MCP", "外掛"];
        let (mut queued, mut sent, mut left, mut failed, mut rl) = (B::new(), B::new(), B::new(), B::new(), B::new());
        let (mut rlwhat, mut rls) = (B::new(), B::new());
        let mut nrl = 0;
        let join = |s: &mut B, sep: &str, x: &[u8]| {
            if !s.is_empty() {
                s.extend_from_slice(sep.as_bytes());
            }
            s.extend_from_slice(x);
        };
        let mut first = true;
        for (a, t, c) in &ags {
            // the plan for this agent (the awk's)
            let mut add: Vec<&[u8]> = Vec::new();
            let mut gone: Vec<(&[u8], Vec<B>)> = KINDS.iter().map(|k| (*k, Vec::new())).collect();
            let mut gd: Vec<&[u8]> = Vec::new();
            let mut ra: Vec<B> = Vec::new();
            let (mut rd, mut ah, mut gh) = (false, false, false);
            let mut seen: Vec<(B, B)> = Vec::new();
            for r in &rows {
                if r[1] != *t || (!r[4].is_empty() && *c != r[4] && !c.starts_with(&cat(&[&r[4], b"/"]))) {
                    continue;
                }
                let k = r[2].as_slice();
                let sk = (k.to_vec(), r[3].clone());
                if r[0] == b"gone" {
                    if !seen.contains(&sk) {
                        seen.push(sk);
                        if let Some(g) = gone.iter_mut().find(|g| g.0 == k) {
                            g.1.push(r[3].clone());
                        } else {
                            gone.push((k, vec![r[3].clone()]));
                        }
                        if !r[4].is_empty() {
                            gd.push(k);
                        }
                    }
                    if k == b"plugin" && hooks.contains(&r[3]) {
                        gh = true;
                    }
                } else if k == b"rule" && verb == b"add" && r[0] == b"add" {
                    if !seen.contains(&sk) {
                        seen.push(sk);
                        ra.push(r[3].clone());
                        if !r[4].is_empty() {
                            rd = true;
                        }
                    }
                } else {
                    add.push(k);
                    if k == b"plugin" && hooks.contains(&r[3]) {
                        ah = true;
                    }
                }
            }
            let (mut rel, mut rld) = (false, false);
            let mut w: Vec<B> = Vec::new();
            for (j, k) in KINDS.iter().enumerate() {
                if add.contains(k) {
                    match need(t, k, ah) {
                        "relaunch" => {
                            rel = true;
                            w.push(kn[j].as_bytes().to_vec());
                        }
                        "reload" => rld = true,
                        _ => {}
                    }
                }
            }
            let off: &str = if gh { if t == b"claude" { "reload" } else { "relaunch" } } else { "" };
            if off == "relaunch" {
                rel = true;
                if !w.iter().any(|x| x == "外掛".as_bytes()) {
                    w.push("外掛".as_bytes().to_vec());
                }
            }
            let mut texts: Vec<B> = Vec::new();
            if !ra.is_empty() && t != b"codex" {
                let ps: Vec<B> = ra.iter().filter_map(|n| rp.iter().find(|y| y.0 == *n).map(|y| y.1.clone())).filter(|x| !x.is_empty()).collect();
                texts.push(cat(&["kit 剛把規則 ".as_bytes(), &list(&ra), " 加到".as_bytes(), if rd { "這個資料夾" } else { "整個帳號" }.as_bytes(), "（這個對話開始時還沒有）：".as_bytes(),
                    &if ps.is_empty() { B::new() } else { cat(&["請先讀 ".as_bytes(), &list(&ps), "，".as_bytes()]) }, "之後照它做".as_bytes()]));
            }
            if !rel {
                for k in KINDS {
                    let g = gone.iter().find(|g| g.0 == k).map(|g| g.1.clone()).unwrap_or_default();
                    if g.is_empty() || (k == b"rule" && t == b"codex") || (k == b"plugin" && off == "reload") {
                        continue;
                    }
                    let wh = if gd.contains(&k) { "這個資料夾" } else { "整個帳號" };
                    let l = list(&g);
                    let (x, y) = match k {
                        b"rule" => ("拿掉規則 ", "：之後不用再照它做"),
                        b"skill" => ("拿掉技能 ", "：之後不要再用它"),
                        b"mcp" => ("拿掉 MCP ", "：之後不要再用它的工具"),
                        _ => ("拿掉外掛 ", "：之後不要再用它的技能和指令"),
                    };
                    texts.push(cat(&["kit 剛從".as_bytes(), wh.as_bytes(), x.as_bytes(), &l, y.as_bytes()]));
                }
            }
            if !rel && (rld || off == "reload") {
                texts.push(b"/reload-plugins".to_vec());
            }
            let n: &str = if rel { "relaunch" } else if !texts.is_empty() { "reload" } else { "none" };
            let what = list(&w);
            // tell_send each, the first that fails and the rest said
            let (mut ok, mut q) = (true, true);
            let mut tx = B::new();
            if !texts.is_empty() {
                for x in texts.iter().filter(|x| !x.is_empty()) {
                    // (#305) 「kit 剛從…拿掉…」: a notice, in at its turn's end (--digest); /reload-plugins typed: queued
                    let ti = if x.starts_with("kit 剛從".as_bytes()) { "digest" } else { "" };
                    if tx.is_empty() && sh.tell_tier(ti, a, x, None, None) {
                        if sh.hc_learned().1 == "old" {
                            q = false;
                        }
                    } else {
                        ok = false;
                        q = false;
                        join(&mut tx, " ／ ", x);
                    }
                }
                if ok && q {
                    join(&mut queued, "、", a);
                } else if ok {
                    join(&mut sent, "、", a);
                } else if sh.hc_learned().1 == "old" {
                    join(&mut left, "；", &cat(&[a, "：".as_bytes(), &tx]));
                } else {
                    join(&mut failed, "；", &cat(&[a, "：".as_bytes(), &tx]));
                }
            } else {
                ok = false;
                q = false;
            }
            if n == "relaunch" {
                nrl += 1;
                rlwhat.extend_from_slice(&cat(&[&what, b"\n"]));
                let fp = fps.iter().find(|x| x.0 == *a).map(|x| x.1.clone()).unwrap_or_default();
                rls.extend_from_slice(&cat(&[a, b"\t", t, b"\t", &what, b"\t", &fp, b"\n"]));
                if nrl <= 6 {
                    join(&mut rl, "、", &cat(&[a, b" ", tool_title(t).as_bytes()]));
                } else if nrl == 7 {
                    rl.extend_from_slice("…".as_bytes());
                }
            }
            if !first {
                js.extend_from_slice(b", ");
            }
            first = false;
            let j = crate::sh::json_s;
            js.extend_from_slice(&cat(&[b"{\"address\": ", &j(a), b", \"tool\": ", &j(t), b", \"need\": \"", n.as_bytes(), b"\", \"sent\": ", if ok && !q { b"true" } else { b"false" }, b", \"queued\": ", if ok && q { b"true" } else { b"false" }, b"}"]));
        }
        if !queued.is_empty() {
            say(json, &cat(&["kit：已排隊告訴 ".as_bytes(), &queued, " 改了什麼（它停下來就送）".as_bytes()]));
        }
        if !sent.is_empty() {
            say(json, &cat(&["kit：已告訴 ".as_bytes(), &sent, " 改了什麼".as_bytes()]));
        }
        if !left.is_empty() {
            say(json, &cat(&["kit：在忙的沒告訴（這台的 hc 還不能排隊，更新 Herdr 就可以）；要的話等它停下來自己打：".as_bytes(), &left]));
        }
        if !failed.is_empty() {
            say(json, &cat(&["kit：沒送出；要的話自己打：".as_bytes(), &failed]));
        }
        let mut wseen: Vec<B> = Vec::new();
        for l in rlwhat.split(|&c| c == b'\n') {
            let mut r = l;
            loop {
                let i = crate::sh::index_of(r, "、".as_bytes());
                let x = &r[..i.unwrap_or(r.len())];
                if !x.is_empty() && !wseen.iter().any(|y| y == x) {
                    wseen.push(x.to_vec());
                }
                match i {
                    Some(i) => r = &r[i + "、".len()..],
                    None => break,
                }
            }
        }
        let rlwhat = wseen.join("、".as_bytes());
        if sh.office_get("relaunch") == b"ask" {
            if nrl != 0 {
                crate::sync_hooks::pending_ask(b"relaunch", &cat(&["要你同意：重開 ".as_bytes(), nrl.to_string().as_bytes(), " 個 agent（".as_bytes(), &rl, "）才讀得到新的".as_bytes(), &rlwhat]));
            }
        } else if nrl != 0 {
            relaunch_put(&kc.conf.join("relaunch.tsv"), &rls);
        }
    }
    if json {
        let v = crate::items::kit_version(&Ck::from_env().lib);
        put(false, &cat(&[b"{\"kit\": ", &crate::sh::json_s(&v), b", \"agents\": [", &js, b"]}\n"]));
    }
}

/// IFS=TAB read -r a t w p : tabs as blanks (runs of them one, none at the ends), the rest in the last
fn read4(l: &[u8]) -> [B; 4] {
    let mut o: [B; 4] = Default::default();
    let mut s = l;
    for (i, slot) in o.iter_mut().enumerate() {
        while s.first() == Some(&b'\t') {
            s = &s[1..];
        }
        if i == 3 {
            let mut e = s.len();
            while e > 0 && s[e - 1] == b'\t' {
                e -= 1;
            }
            *slot = s[..e].to_vec();
            break;
        }
        let j = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        *slot = s[..j].to_vec();
        s = &s[j..];
    }
    o
}

/// relaunch_put ROWS : those rows over the ones of the same address; the others kept while their program runs
fn relaunch_put(f: &std::path::Path, rows: &[u8]) {
    let new: Vec<B> = rows.split(|&c| c == b'\n').filter_map(|l| { let a = l.split(|&c| c == b'\t').next().unwrap_or(b""); (!a.is_empty()).then(|| a.to_vec()) }).collect();
    let mut all = rows.to_vec();
    if let Ok(old) = std::fs::read(f) {
        for l in crate::sync_files::records(&old) {
            let a = l.split(|&c| c == b'\t').next().unwrap_or(b"");
            if !new.iter().any(|x| x == a) {
                all.extend_from_slice(&cat(&[l, b"\n"]));
            }
        }
    }
    let mut o = B::new();
    for l in crate::sync_files::records(&all) {
        let [a, t, w, p] = read4(l);
        if a.is_empty() || (!p.is_empty() && !crate::pending::alive(&p)) {
            continue;
        }
        o.extend_from_slice(&cat(&[&a, b"\t", &t, b"\t", &w, b"\t", &p, b"\n"]));
    }
    let t = f.with_extension(format!("tsv.{}", std::process::id()));
    if std::fs::write(&t, &o).and_then(|_| std::fs::rename(&t, f)).is_err() {
        let _ = std::fs::remove_file(&t);
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn creds() {
        for (u, y) in [(&b"https://tok@h/x"[..], true), (b"HTTP://u:p@ss@h", true), (b"ssh://u:pw@h/x", true), (b"ssh://git@h:22/x", false), (b"git@h:x", false), (b"https://h/a@b", false), (b"a b://u:p@h", false)] {
            assert_eq!(super::has_creds(u), y, "{}", String::from_utf8_lossy(u));
        }
    }
}
