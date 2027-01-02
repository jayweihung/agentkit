//! Claude's (and Codex's) hooks and status line in Rust (#291): kit statusline, kit subagent-hook, kit handoff-hook; the same
//! bytes out and the same files as unix/kit's. unix/kit hands them over before it reads the rest of itself (they run on every
//! update of the status line, every prompt, every sub-agent).

use crate::card::Card;
use crate::llm::Llm;
use crate::sh::*;
use crate::Kit;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// what a hook read on stdin, a UTF-8 BOM in front taken off on Windows, as kit.ps1's Read-Stdin (PowerShell pipes one in: a
/// JSON parser that met it read nothing, and codex-guard, sendcheck let everything through)
pub(crate) fn no_bom(mut b: B) -> B {
    if cfg!(windows) && b.starts_with(b"\xef\xbb\xbf") {
        b.drain(..3);
    }
    b
}
/// a hook's stdin, all of it (no_bom): codex-guard, handoff-hook, subagent-hook, task stopcheck --hook, task sendcheck
pub(crate) fn stdin_all() -> B {
    let mut b = B::new();
    let _ = std::io::stdin().read_to_end(&mut b);
    no_bom(b)
}
/// $(...): the new lines at the end taken off
pub(crate) fn chomp(mut b: B) -> B {
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}
pub(crate) fn claude_dir() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude"),
    }
}
/// the kit process the agent ran: KIT_RS_PID (main.rs: the outermost kit-rs, which a kit-rs it ran itself inherits), else this
/// one (Windows: kit.cmd's, this one's parent)
pub(crate) fn kit_pid() -> i64 {
    s(&env("KIT_RS_PID")).parse::<i64>().unwrap_or(if cfg!(windows) { crate::os::parent_id() } else { std::process::id() } as i64)
}

// ---------- awk's match() on what Claude hands over (LC_ALL=C), [ \t\r\n] its blanks ----------
fn aws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}
/// "K"[ \t\r\n]*:[ \t\r\n]* at i: where its match ends
fn key_at(s: &[u8], i: usize, k: &[u8]) -> Option<usize> {
    let r = &s[i..];
    if r.len() < k.len() + 2 || r[0] != b'"' || &r[1..1 + k.len()] != k || r[1 + k.len()] != b'"' {
        return None;
    }
    let mut q = i + k.len() + 2;
    while q < s.len() && aws(s[q]) {
        q += 1;
    }
    if s.get(q) != Some(&b':') {
        return None;
    }
    q += 1;
    while q < s.len() && aws(s[q]) {
        q += 1;
    }
    Some(q)
}
/// the leftmost "K": whose value F takes: F's result
fn first<T>(s: &[u8], k: &[u8], f: impl Fn(usize) -> Option<T>) -> Option<T> {
    (0..s.len()).find_map(|i| key_at(s, i, k).and_then(&f))
}
fn digits_at(s: &[u8], q: usize) -> usize {
    s[q..].iter().take_while(|c| c.is_ascii_digit()).count()
}
/// after(s, k): the text after the last "K":, else all of it
fn after<'a>(s: &'a [u8], k: &[u8]) -> &'a [u8] {
    let (mut p, mut i) = (None, 0);
    while i < s.len() {
        match key_at(s, i, k) {
            Some(e) => {
                p = Some(e);
                i = e;
            }
            None => i += 1,
        }
    }
    p.map_or(s, |p| &s[p..])
}
/// num(s, k): the digits of the first "K": followed by some
fn num(s: &[u8], k: &[u8]) -> B {
    first(s, k, |q| {
        let n = digits_at(s, q);
        (n > 0).then(|| s[q..q + n].to_vec())
    })
    .unwrap_or_default()
}
/// str(s, k): the first "K": "..." (no escapes: up to the next ")
fn str_(s: &[u8], k: &[u8]) -> B {
    first(s, k, |q| {
        if s.get(q) != Some(&b'"') {
            return None;
        }
        let e = s[q + 1..].iter().position(|&c| c == b'"')?;
        Some(s[q + 1..q + 1 + e].to_vec())
    })
    .unwrap_or_default()
}
/// "used_percentage": N[.N] (the first) as sprintf("%d", v + 0.5)
fn pct_of(s: &[u8]) -> B {
    first(s, b"used_percentage", |q| {
        let mut n = digits_at(s, q);
        if n == 0 {
            return None;
        }
        if s.get(q + n) == Some(&b'.') && digits_at(s, q + n + 1) > 0 {
            n += 1 + digits_at(s, q + n + 1);
        }
        let v: f64 = std::str::from_utf8(&s[q..q + n]).ok()?.parse().ok()?;
        Some(((v + 0.5) as i64).to_string().into_bytes())
    })
    .unwrap_or_default()
}
fn n(b: &[u8]) -> f64 {
    crate::awk::num(b)
}

// ---------- grep -oE on each line (str_of, num_of): [[:space:]] without the new line ----------
fn gsp(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | 0x0b | 0x0c)
}
fn gkey_at(l: &[u8], i: usize, k: &[u8]) -> Option<usize> {
    let r = &l[i..];
    if r.len() < k.len() + 2 || r[0] != b'"' || &r[1..1 + k.len()] != k || r[1 + k.len()] != b'"' {
        return None;
    }
    let mut q = i + k.len() + 2;
    while q < l.len() && gsp(l[q]) {
        q += 1;
    }
    if l.get(q) != Some(&b':') {
        return None;
    }
    q += 1;
    while q < l.len() && gsp(l[q]) {
        q += 1;
    }
    Some(q)
}
/// str_of KEY JSON : the first "KEY": "value" on a line, its value
pub fn str_of(k: &[u8], j: &[u8]) -> B {
    for l in j.split(|&c| c == b'\n') {
        for i in 0..l.len() {
            if let Some(q) = gkey_at(l, i, k) {
                if l.get(q) == Some(&b'"') {
                    if let Some(e) = l[q + 1..].iter().position(|&c| c == b'"') {
                        return l[q + 1..q + 1 + e].to_vec();
                    }
                }
            }
        }
    }
    B::new()
}
/// num_of KEY JSON : the first "KEY": N on a line, its whole part
pub fn num_of(k: &[u8], j: &[u8]) -> B {
    for l in j.split(|&c| c == b'\n') {
        for i in 0..l.len() {
            if let Some(q) = gkey_at(l, i, k) {
                let d = l[q..].iter().take_while(|c| c.is_ascii_digit()).count();
                if d > 0 {
                    return l[q..q + d].to_vec();
                }
            }
        }
    }
    B::new()
}
/// after_key KEY TEXT : each line from after its last "KEY": (sed's greedy .*)
fn after_key(k: &[u8], t: &[u8]) -> B {
    let mut o = B::new();
    for (x, l) in t.split(|&c| c == b'\n').enumerate() {
        if x > 0 {
            o.push(b'\n');
        }
        let e = (0..l.len()).rev().find_map(|i| gkey_at(l, i, k));
        o.extend_from_slice(e.map_or(l, |e| &l[e..]));
    }
    o
}

// ---------- settings.json (json_get) ----------
/// json_get FILE PATH | tr -d '" ' : the leaf at PATH (keys joined by .); an object or array there: "{" (not a number)
fn json_get_leaf(leaves: &[(Vec<B>, B)], path: &[u8]) -> B {
    let want: Vec<&[u8]> = path.split(|&c| c == b'.').collect();
    for (k, v) in leaves {
        if k.len() >= want.len() && k.iter().zip(&want).all(|(a, b)| a.as_slice() == *b) {
            return if k.len() == want.len() { v.iter().copied().filter(|&c| c != b'"' && c != b' ').collect() } else { b"{".to_vec() };
        }
    }
    B::new()
}
/// setting_window MODEL : the window settings.json's autoCompactWindow sets for it (modelSettings.<model>, else the top one)
pub(crate) fn setting_window(model: &[u8]) -> B {
    let Ok(j) = crate::nf::read(claude_dir().join("settings.json")) else { return B::new() };
    let m = model.strip_suffix(b"[1m]").unwrap_or(model);
    let l = leaves(&j);
    let mut w = json_get_leaf(&l, &cat(&[b"modelSettings.", m, b".autoCompactWindow"]));
    if w.is_empty() {
        w = json_get_leaf(&l, b"autoCompactWindow");
    }
    if digits(&w) {
        w
    } else {
        B::new()
    }
}

// ---------- processes ----------
/// claude_pid : the Claude above kit's parent (8 at most)
fn claude_pid() -> Option<i64> {
    let t = ps_table();
    let top = s(&env("KIT_PROC_TOP")).parse::<i64>().unwrap_or(0);
    let me = kit_pid();
    if me == top {
        return None; // (ME the top itself, Windows' kit_pid in a test: nothing above it looked at)
    }
    let mut p = t.iter().find(|x| x.0 == me)?.1;
    for _ in 0..8 {
        if p <= 1 {
            break;
        }
        let r = t.iter().find(|x| x.0 == p)?;
        if Llm::Claude.runs_as(&r.2, &r.3) {
            return Some(p);
        }
        p = if p == top { 0 } else { r.1 };
    }
    None
}
/// the parent of the kit process (kit_pid)
fn kit_ppid() -> i64 {
    cmd_out("ps", &["-o", "ppid=", "-p", &kit_pid().to_string()]).map(|v| n(&v) as i64).unwrap_or(0)
}
fn tty_of(p: i64) -> B {
    let t: B = cmd_out("ps", &["-o", "tty=", "-p", &p.to_string()]).unwrap_or_default().into_iter().filter(|&c| c != b' ').collect();
    if matches!(t.as_slice(), b"" | b"?" | b"??") {
        B::new()
    } else {
        t
    }
}
struct Top(Option<B>);
impl Top {
    fn get(&mut self) -> B {
        self.0.get_or_insert_with(crate::sh::tab_of_parents).clone()
    }
}

/// herdr_state STATE, its tab_of_parents worked out when needed (kit task stopcheck --hook; Windows: kit.ps1's Herdr-State, no parent's terminal there)
pub(crate) fn herdr_now(st: &str) {
    herdr_state(st, &mut Top(None));
}
/// the program whose hook this is, of those whose state is told here. Claude says so itself; another is looked for above
fn hook_of() -> Option<Llm> {
    if env("CLAUDECODE") == b"1" {
        return Some(Llm::DEFAULT);
    }
    // (the nearest one, whichever: what another is run from is not it)
    Llm::of(&crate::sync::comm(crate::sync::above(|_| true)?)).filter(|l| l.state_by_hooks())
}
/// herdr_state STATE : its state to Herdr (OSC 7501 on the terminal of the first parent that has one)
fn herdr_state(st: &str, top: &mut Top) {
    let here = !env("HC_TERMINAL_ID").is_empty();
    if !here && (cfg!(windows) || top.get().is_empty()) {
        return;
    }
    let Some(app) = hook_of().map(Llm::reports_as) else { return };
    if cfg!(windows) {
        // (hooks run in a hidden console there: hc report, as kit.ps1's Herdr-State; an older hc: nothing)
        let _ = Sh::new(Kit::from_env().conf).hc(&[b"report", st.as_bytes(), b"--app", app.as_bytes()]);
        return;
    }
    let (mut p, mut t) = (kit_ppid(), B::new());
    for _ in 0..6 {
        if p <= 1 {
            break;
        }
        t = tty_of(p);
        if !t.is_empty() {
            break;
        }
        p = proc_ppid(p);
    }
    if t.is_empty() {
        return;
    }
    let dev = crate::sh::p(&cat(&[b"/dev/", &t]));
    if let Ok(mut f) = crate::nf::OpenOptions::new().write(true).open(dev) {
        use std::io::Write;
        // (in one write: write! on a file is one for each piece, and what the program draws in between cuts the sequence,
        // its tail then shown as text in the input box)
        let _ = f.write_all(format!("\x1b]7501;state={st}:app={app}\x1b\\").as_bytes());
    }
}
/// mkdir -p DIR; printf ... > DIR/.NAME.$$ && mv -f it DIR/NAME (errors: nothing)
fn put_file(dir: &Path, tmp: &str, name: &str, b: &[u8]) {
    if crate::nf::create_dir_all(dir).is_err() {
        return;
    }
    let t = dir.join(tmp);
    if crate::nf::write(&t, b).is_ok() {
        let _ = crate::nf::rename(&t, dir.join(name));
    }
}

/// kit statusline : what Claude's statusLine runs (stdin: what Claude hands over)
pub fn statusline_main() -> i32 {
    crate::sh::json_out(true); // (Windows: the line ends in LF, as kit.ps1's)
    let mut j = B::new();
    let raw = stdin_all();
    for l in lines(&raw) {
        j.extend_from_slice(l);
        j.push(b'\n');
    }
    let j = j.as_slice();
    let mut pct = pct_of(j);
    let mut u = B::new();
    if let Some(i) = index_of(j, b"\"current_usage\"") {
        if j[i..].contains(&b'{') {
            let c = after(j, b"current_usage");
            if !c.starts_with(b"null") {
                let v = n(&num(c, b"input_tokens")) + n(&num(c, b"cache_creation_input_tokens")) + n(&num(c, b"cache_read_input_tokens"));
                u = (v as i64).to_string().into_bytes();
            }
        }
    }
    let mut d = str_(j, b"project_dir");
    if d.is_empty() {
        d = str_(j, b"cwd");
    }
    let mut lim = B::new();
    if index_of(j, b"\"rate_limits\"").is_some() {
        let r = after(j, b"rate_limits");
        let mut ws = B::new();
        for (w, m) in [(&b"five_hour"[..], "300"), (&b"seven_day"[..], "10080")] {
            if index_of(r, &cat(&[b"\"", w, b"\""])).is_none() {
                continue;
            }
            let mut o = after(r, w);
            if let Some(e) = o.iter().position(|&c| c == b'}') {
                o = &o[..e];
            }
            let p = pct_of(o);
            let t = num(o, b"resets_at");
            if p.is_empty() {
                continue;
            }
            if !ws.is_empty() {
                ws.extend_from_slice(b", ");
            }
            let rs: B = if t.is_empty() { b"null".to_vec() } else { cat(&[&t, b"000"]) };
            ws.extend_from_slice(&cat(&[b"{\"id\": \"", w, b"\", \"pct\": ", &p, b", \"minutes\": ", m.as_bytes(), b", \"resets_at\": ", &rs, b"}"]));
        }
        if !ws.is_empty() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0); // (awk's srand(): the clock, not the tests' date)
            lim = cat(&[format!("{{\"at\": {now}000, \"windows\": [").as_bytes(), &ws, b"]}"]);
        }
    }
    let mut w = num(j, b"context_window_size");
    let sid = str_(j, b"session_id");
    let model = str_(after(j, b"model"), b"id");
    let name = str_(j, b"display_name");
    let tp = str_(j, b"transcript_path");
    // (bash reads them back with IFS=US read: a field holding a US or a new line would shift them; JSON has neither)
    let ctx = Kit::from_env().conf.join("ctx");
    let me = std::process::id();
    if let Some(pid) = claude_pid() {
        let or_null = |x: &B| if x.is_empty() { b"null".to_vec() } else { x.clone() };
        let b = cat(&[
            format!("{{\"pid\": {pid}, \"session\": ").as_bytes(),
            &json_s(&sid),
            b", \"used\": ",
            &or_null(&u),
            b", \"window\": ",
            &or_null(&w),
            b", \"pct\": ",
            &or_null(&pct),
            b", \"model\": ",
            &json_s(&model),
            b", \"transcript\": \"",
            &tp,
            b"\", \"cwd\": \"",
            &d,
            b"\"}\n",
        ]);
        put_file(&ctx, &format!(".claude-{pid}.{me}"), &format!("claude-{pid}.json"), &b);
    }
    if !lim.is_empty() {
        put_file(&ctx, &format!(".claude-usage.{me}"), "claude-usage.json", &cat(&[&lim, b"\n"]));
    }
    let st = crate::nf::read(claude_dir().join("settings.json")).unwrap_or_default();
    if index_of(&st, b"autoCompactWindow").is_some() {
        let sw = setting_window(&model);
        if !sw.is_empty() && sw != w && !u.is_empty() {
            w = sw;
            let (uu, ww) = (n(&u) as i64, n(&w) as i64);
            if ww != 0 {
                pct = ((uu * 100 + ww / 2) / ww).to_string().into_bytes();
            }
        }
    }
    if pct.is_empty() && !u.is_empty() && !w.is_empty() && n(&w) > 0.0 {
        let (uu, ww) = (n(&u) as i64, n(&w) as i64);
        pct = ((uu * 100 + ww / 2) / ww).to_string().into_bytes();
    }
    let name: &[u8] = if name.is_empty() { b"Claude" } else { &name };
    let out = if !pct.is_empty() && !w.is_empty() {
        cat(&[name, " · context ".as_bytes(), &pct, "%（".as_bytes(), (n(&u) as i64 / 1000).to_string().as_bytes(), "k / ".as_bytes(), (n(&w) as i64 / 1000).to_string().as_bytes(), "k）\n".as_bytes()])
    } else {
        cat(&[name, b"\n"])
    };
    put(false, &out);
    0
}

/// kit subagent-hook : Claude's and Codex's SubagentStop: kit event on subagent-<its agent_id> done when an action waits for it (says
/// nothing). (Codex's record has nothing of a command left running: each stop of its subagent is done)
pub fn subagent_main() -> i32 {
    let inp = chomp(stdin_all());
    let k: B = str_of(b"agent_id", &inp).iter().map(|c| c.to_ascii_lowercase()).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-').collect();
    if k.is_empty() {
        return 0;
    }
    let f = str_of(b"agent_transcript_path", &inp);
    let (r, left): (&[u8], Vec<(B, B)>) = if f.is_empty() { (b"done", Vec::new()) } else { crate::nf::read(p(&f)).map_or((&b"done"[..], Vec::new()), |d| sub_state(&d)) };
    // (#152 action 76) handing back with a shell of its own still running in the background (not named in what it hands back):
    // not let go, told to stop it or say why it stays (no event: it is not done)
    if !left.is_empty() {
        let mut m = B::new();
        for (id, c) in &left {
            m.extend_from_slice(&cat(&["你開的背景 shell ".as_bytes(), id, "（".as_bytes(), c, "）還在跑：".as_bytes()]));
        }
        m.extend_from_slice("停掉（TaskStop）或在交回的報告裡說明為什麼要留（寫它的 ID），再交回".as_bytes());
        put(false, &cat(&[b"{\"decision\": \"block\", \"reason\": ", &json_s(&m), b"}\n"]));
        return 0;
    }
    let mut k = cat(&[b"subagent-", &k]);
    k.truncate(40);
    let kit = Kit::from_env();
    if Sh::new(kit.conf.clone()).office_get("tasks").is_empty() || !env("KIT_TASKS_HERE").is_empty() {
        // the cards here and none waits for it: not even kept
        if !kit.task_files().iter().any(|(n, d)| Card::from_bytes(n, d).waits_on(b"on", &k)) {
            return 0;
        }
    }
    let note = str_of(b"agent_type", &inp);
    let mut c = kit_cmd(&[b"event", b"on", &k, r, b"--note", &note]);
    if r != b"done" {
        c.env("KIT_EVENT_PROG", "1"); // (kept as its progress, no one woken)
    }
    let _ = c.status();
    0
}

/// SUBAGENT_AWK : a sub-agent's transcript: "done" (its last reply hands back, or nothing it started in the background still
/// running), else "paused"; and when it hands back (#152 action 76): the shells it started with Bash run_in_background still
/// running that its hand back does not name, (id, its command's first 40 characters)
fn sub_state(d: &[u8]) -> (&'static [u8], Vec<(B, B)>) {
    let mut a: &[u8] = b"";
    let mut run: Vec<B> = Vec::new();
    let (mut shells, mut cmds): (Vec<(B, B)>, Vec<(B, B)>) = (Vec::new(), Vec::new());
    // "KEY":"value" right after where K is in L (a JSON string's own \" kept out of its end)
    let val = |l: &[u8], k: &[u8]| -> Option<B> {
        let s = &l[index_of(l, k)? + k.len()..];
        let mut e = 0;
        while e < s.len() && s[e] != b'"' {
            e += if s[e] == b'\\' { 2 } else { 1 };
        }
        Some(s[..e.min(s.len())].to_vec())
    };
    let id = |x: &[u8]| -> Option<B> { let e = x.iter().position(|&c| c == b'"').unwrap_or(x.len()); let v = &x[..e]; (!v.is_empty() && v.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())).then(|| v.to_vec()) };
    for l in lines(d) {
        if index_of(l, b"\"type\":\"assistant\"").is_some() {
            a = l;
            // each tool_use's id and, a Bash one, its command
            let mut s = l;
            while let Some(i) = index_of(s, b"\"type\":\"tool_use\",\"id\":\"") {
                s = &s[i..];
                let nx = index_of(&s[1..], b"\"type\":\"tool_use\"").map_or(s.len(), |j| j + 1);
                if let (Some(id), Some(c)) = (val(&s[..nx], b"\"id\":\""), val(&s[..nx], b"\"command\":\"")) {
                    cmds.push((id, c));
                }
                s = &s[nx..];
            }
            continue;
        }
        if let (Some(x), Some(t)) = (val(l, b"\"backgroundTaskId\":\""), val(l, b"\"tool_use_id\":\"")) {
            shells.push((x, t));
        }
        for pat in [&b"\"backgroundTaskId\":\""[..], b"\"status\":\"async_launched\",\"agentId\":\""] {
            let mut s = l;
            while let Some(i) = index_of(s, pat) {
                s = &s[i + pat.len()..];
                if let Some(x) = id(s) {
                    if !run.contains(&x) {
                        run.push(x);
                    }
                }
            }
        }
        let mut s = l;
        while let Some(i) = index_of(s, b"<task-id>") {
            s = &s[i + 9..];
            let Some(e) = index_of(s, b"</task-id>") else { break };
            let x = &s[..e];
            let mut t = &s[e + 10..];
            if let Some(j) = index_of(t, b"<task-id>") {
                t = &t[..j];
            }
            if !x.is_empty() && x.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && index_of(t, b"<status>").is_some() {
                run.retain(|r| r != x);
            }
        }
        let mut s = l;
        while let Some(i) = index_of(s, b"stopped task: ") {
            s = &s[i + 14..];
            let n = s.iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).count();
            if n > 0 {
                run.retain(|r| r != &s[..n]);
            }
        }
    }
    let back = index_of(a, b"\"name\":\"SubagentHandback\"").is_some();
    let left: Vec<(B, B)> = if back {
        shells
            .into_iter()
            .filter(|(x, _)| run.contains(x) && index_of(a, x).is_none())
            .map(|(x, t)| {
                let c = cmds.iter().find(|(i, _)| *i == t).map(|(_, c)| c.clone()).unwrap_or_default();
                let c = String::from_utf8_lossy(&c).replace("\\n", " ").replace("\\\"", "\"");
                (x, c.chars().take(40).collect::<String>().into_bytes())
            })
            .collect()
    } else {
        Vec::new()
    };
    (if back || run.is_empty() { b"done" } else { b"paused" }, left)
}

/// kit itself: KIT_RS (a test's kit-rs), else the kit-rs in kit's folder (this one replaced by kit self-update while it runs:
/// the new one), else this one; Windows: this kit-rs.exe (kit there is a .cmd Command::new does not find; kit.cmd's HOME and
/// AGENTKIT_CONFIG are this process's already)
pub(crate) fn kit_exe() -> std::ffi::OsString {
    let me = || std::env::current_exe().map(|x| x.into_os_string()).unwrap_or_else(|_| "kit".into());
    if cfg!(windows) {
        return me();
    }
    if let Some(k) = std::env::var_os("KIT_RS").filter(|v| !v.is_empty()) {
        return k;
    }
    let k = crate::status::kit_lib().join("kit-rs");
    if k.is_file() { k.into_os_string() } else { me() }
}
/// (a kit run as a command is its own kit process, as unix/kit's $$ was: KIT_RS_PID not passed on; Windows: passed on, as before)
pub(crate) fn kit_self() -> Command {
    let mut c = Command::new(kit_exe());
    if cfg!(unix) {
        c.env_remove("KIT_RS_PID");
    }
    c
}
/// kit ARGS (kit_self), its words not kept
pub(crate) fn kit_cmd(args: &[&[u8]]) -> Command {
    use crate::os::OsStrExt;
    let mut c = kit_self();
    for a in args {
        c.arg(std::ffi::OsStr::from_bytes(a));
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

const HANDOFF_AT: [i64; 2] = [80, 90];

/// handoff_ctx (not omp's: handoff_main): (used, window, pct) when it is to be said (the mark written)
fn handoff_nums(inp: &[u8], ctx: &Path) -> Option<(i64, i64, i64)> {
    let sid: B = str_of(b"session_id", inp).into_iter().filter(|c| c.is_ascii_alphanumeric() || *c == b'-').collect();
    let tp = str_of(b"transcript_path", inp);
    // (case: */.codex/sessions/*|*/sessions/*/rollout-*.jsonl)
    let mut codex = index_of(&tp, b"/.codex/sessions/").is_some()
        || index_of(&tp, b"/sessions/").is_some_and(|i| index_of(&tp[i + 10..], b"/rollout-").is_some_and(|r| tp.len() >= i + 10 + r + 9 + 6 && tp.ends_with(b".jsonl")));
    let (u, w, pct, pid);
    // (Windows: kit.ps1's Handoff-Ctx: the path's JSON escapes undone (Ctx-Unjs), \ or / between folders, an omp session's too)
    let tp = if cfg!(windows) { ctx_unjs(&tp) } else { tp };
    if cfg!(windows) {
        codex = win_codex(&tp);
    }
    // (case: "$OMP_DIR"/sessions/*.jsonl|*/.omp/agent/sessions/*.jsonl, before Codex's)
    let omp = if cfg!(windows) { win_omp(&tp) } else { tp.ends_with(b".jsonl") && (tp.starts_with(&cat(&[&omp_dir(), b"/sessions/"])) || index_of(&tp, b"/.omp/agent/sessions/").is_some()) };
    if omp {
        if !p(&tp).is_file() {
            return None;
        }
        let (uu, ww, pc) = omp_ctx(&p(&tp))?;
        (u, w, pct, pid) = (uu, ww, pc, sid.clone());
        return handoff_mark(ctx, &sid, &pid, u, w, pct);
    }
    if codex {
        let f = p(&tp);
        if !f.is_file() {
            return None;
        }
        pid = sid.clone();
        let line = ctx_scan_last(&f);
        let uu = num_of(b"total_tokens", &after_key(b"last_token_usage", &line));
        let ww = num_of(b"model_context_window", &line);
        if uu.is_empty() || ww.is_empty() || n(&ww) <= 0.0 {
            return None;
        }
        (u, w) = (n(&uu) as i64, n(&ww) as i64);
        pct = codex_pct(u, w);
    } else {
        let Some(cp) = claude_pid() else { return None };
        pid = cp.to_string().into_bytes();
        let Ok(j) = crate::nf::read(ctx.join(format!("claude-{cp}.json"))) else { return None };
        let j = chomp(j);
        let uu = num_of(b"used", &j);
        let mut ww = setting_window(&str_of(b"model", &j));
        if ww.is_empty() {
            ww = num_of(b"window", &j);
        }
        if uu.is_empty() || ww.is_empty() || n(&ww) <= 0.0 {
            return None;
        }
        (u, w) = (n(&uu) as i64, n(&ww) as i64);
        pct = (u * 100 + w / 2) / w;
    }
    handoff_mark(ctx, &sid, &pid, u, w, pct)
}
/// handoff_ctx's end: the mark of the level PCT reached written, (U, W, PCT) when it is new
fn handoff_mark(ctx: &Path, sid: &[u8], pid: &[u8], u: i64, w: i64, pct: i64) -> Option<(i64, i64, i64)> {
    let mark = ctx.join(s(&cat(&[b"handoff-", if sid.is_empty() { pid } else { sid }])));
    let lvl = HANDOFF_AT.iter().filter(|&&a| pct >= a).last().copied().unwrap_or(0);
    if lvl == 0 {
        let _ = crate::nf::remove_file(&mark);
        return None;
    }
    if let Ok(t) = crate::nf::read(&mark) {
        let t = s(&chomp(t));
        let t = if t.is_empty() { "0".to_string() } else { t };
        if t.trim().parse::<i64>().is_ok_and(|t| t >= lvl) {
            return None;
        }
    }
    let _ = crate::nf::create_dir_all(ctx);
    if crate::nf::write(&mark, format!("{lvl}\n")).is_err() {
        return None;
    }
    old_marks(ctx, 7);
    Some((u, w, pct))
}
/// kit.ps1's Ctx-Unjs: a JSON string's text (\\\\ then \\" then \\/, one after another)
pub(crate) fn ctx_unjs(x: &[u8]) -> B {
    let r = |a: &[u8], f: &[u8], t: &[u8]| -> B {
        let mut o = B::new();
        let mut i = 0;
        while i < a.len() {
            if a[i..].starts_with(f) {
                o.extend_from_slice(t);
                i += f.len();
            } else {
                o.push(a[i]);
                i += 1;
            }
        }
        o
    };
    r(&r(&r(x, b"\\\\", b"\\"), b"\\\"", b"\""), b"\\/", b"/")
}
/// PowerShell's -match (case not minded) of RE's kind: the parts in order, each a folder name ([\\/] between them), the last part's
/// name ending END (none: anything after it)
fn win_path_has(tp: &[u8], parts: &[&[u8]], end: &[u8]) -> bool {
    let low: B = tp.to_ascii_lowercase();
    let sep = |c: u8| c == b'/' || c == b'\\';
    let comps: Vec<&[u8]> = low.split(|&c| sep(c)).collect();
    // a folder run PARTS somewhere (each a whole name, the first after a separator), then what END says
    (1..comps.len()).any(|i| comps.len() > i + parts.len() && parts.iter().enumerate().all(|(k, x)| comps[i + k] == *x) && low.ends_with(end))
}
/// Handoff-Ctx's omp: under OmpDir/sessions (Ctx-Under), or [\\/].omp[\\/]agent[\\/]sessions[\\/]….jsonl
fn win_omp(tp: &[u8]) -> bool {
    let od = match std::env::var_os("PI_CODING_AGENT_DIR").filter(|v| !v.is_empty()) {
        Some(v) => v.into_encoded_bytes(),
        None => cat(&[&env("HOME"), b"\\.omp/agent"]),
    };
    let norm = |x: &[u8]| -> B { x.iter().map(|&c| if c == b'/' { b'\\' } else { c.to_ascii_lowercase() }).collect() };
    let mut d = norm(&cat(&[&od, b"\\sessions"]));
    while d.last() == Some(&b'\\') {
        d.pop();
    }
    d.push(b'\\');
    (!tp.is_empty() && norm(tp).starts_with(&d)) || win_path_has(tp, &[b".omp", b"agent", b"sessions"], b".jsonl")
}
/// Handoff-Ctx's Codex: [\\/].codex[\\/]sessions[\\/], or [\\/]sessions[\\/]…[\\/]rollout-*.jsonl (case not minded)
fn win_codex(tp: &[u8]) -> bool {
    let low = tp.to_ascii_lowercase();
    let sep = |c: u8| c == b'/' || c == b'\\';
    if win_path_has(tp, &[b".codex", b"sessions"], b"") {
        return true;
    }
    let Some(li) = low.iter().rposition(|&c| sep(c)) else { return false };
    let last = &low[li + 1..];
    last.starts_with(b"rollout-") && last.ends_with(b".jsonl") && (0..li).any(|i| sep(low[i]) && low[i + 1..].starts_with(b"sessions") && low.get(i + 9).is_some_and(|&c| sep(c)) && i + 9 < li)
}
/// kit.ps1's Num-Of (the first "K": N, its whole part), Str-Of (the first "K": "…"), After-Key (after the last "K":)
fn ps_num(k: &[u8], t: &[u8]) -> B {
    let q = cat(&[b"\"", k, b"\""]);
    let mut i = 0;
    while let Some(j) = index_of(&t[i..], &q) {
        let mut x = i + j + q.len();
        while x < t.len() && t[x].is_ascii_whitespace() {
            x += 1;
        }
        if t.get(x) == Some(&b':') {
            x += 1;
            while x < t.len() && t[x].is_ascii_whitespace() {
                x += 1;
            }
            let d = t[x..].iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 0 {
                return t[x..x + d].to_vec();
            }
        }
        i += j + 1;
    }
    B::new()
}
fn ps_str(k: &[u8], t: &[u8]) -> B {
    let q = cat(&[b"\"", k, b"\""]);
    let mut i = 0;
    while let Some(j) = index_of(&t[i..], &q) {
        let mut x = i + j + q.len();
        while x < t.len() && t[x].is_ascii_whitespace() {
            x += 1;
        }
        if t.get(x) == Some(&b':') {
            x += 1;
            while x < t.len() && t[x].is_ascii_whitespace() {
                x += 1;
            }
            if t.get(x) == Some(&b'"') {
                if let Some(e) = t[x + 1..].iter().position(|&c| c == b'"') {
                    return t[x + 1..x + 1 + e].to_vec();
                }
            }
        }
        i += j + 1;
    }
    B::new()
}
fn ps_after<'a>(k: &[u8], t: &'a [u8]) -> &'a [u8] {
    let q = cat(&[b"\"", k, b"\""]);
    let mut best = None;
    let mut i = 0;
    while let Some(j) = index_of(&t[i..], &q) {
        let mut x = i + j + q.len();
        while x < t.len() && t[x].is_ascii_whitespace() {
            x += 1;
        }
        if t.get(x) == Some(&b':') {
            x += 1;
            while x < t.len() && t[x].is_ascii_whitespace() {
                x += 1;
            }
            best = Some(x);
        }
        i += j + 1;
    }
    best.map_or(t, |x| &t[x..])
}
/// kit.ps1's Omp-Scan F N: (which, the last reply, the last compaction, the last model change, text bytes and images after the reply)
fn omp_scan(f: &Path, lim: u64) -> (&'static str, B, B, B, i64, i64) {
    use std::io::{Seek, SeekFrom};
    let (mut a, mut c, mut m) = (B::new(), B::new(), B::new());
    let (mut an, mut cn, mut tb, mut im) = (0usize, 0usize, 0i64, 0i64);
    let Ok(mut h) = crate::nf::File::open(f) else { return ("", a, c, m, 0, 0) };
    let size = h.metadata().map(|m| m.len()).unwrap_or(0);
    let cut = lim > 0 && size > lim;
    if cut {
        let _ = h.seek(SeekFrom::Start(size - lim));
    }
    let mut b = B::new();
    let _ = h.read_to_end(&mut b);
    let mut ls: Vec<&[u8]> = b.split(|&x| x == b'\n').collect();
    if b.ends_with(b"\n") {
        ls.pop();
    }
    if cut && !ls.is_empty() {
        ls.remove(0); // (cut off in the middle)
    }
    for (k, l) in ls.into_iter().enumerate() {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let i = k + 1;
        let has = |x: &[u8]| index_of(l, x).is_some();
        if has(b"\"role\":\"assistant\"") && !has(b"\"stopReason\":\"aborted\"") && !has(b"\"stopReason\":\"error\"") {
            (a, an, tb, im) = (l.to_vec(), i, 0, 0);
            continue;
        }
        if has(b"\"type\":\"compaction\"") || has(b"\"type\":\"reset_boundary\"") {
            (c, cn) = (l.to_vec(), i);
        }
        if has(b"\"type\":\"model_change\"") {
            m = l.to_vec();
        }
        if an > 0 && has(b"\"type\":\"message\"") {
            let s = index_of(l, b",\"details\":").map_or(l, |k| &l[..k]);
            let mut x = 0;
            while let Some(j) = index_of(&s[x..], b"\"type\":\"image\"") {
                im += 1;
                x += j + 14;
            }
            // TextRx: "text":"(?:[^"\\]|\\.)*", each match's bytes less the 9 of "text":""
            let mut x = 0;
            while let Some(j) = index_of(&s[x..], b"\"text\":\"") {
                let st = x + j;
                let mut e = st + 8;
                let mut ok = false;
                while e < s.len() {
                    match s[e] {
                        b'\\' if e + 1 < s.len() => e += 2,
                        b'\\' => break,
                        b'"' => {
                            ok = true;
                            break;
                        }
                        _ => e += 1,
                    }
                }
                if ok {
                    tb += (e + 1 - st) as i64 - 9;
                    x = e + 1;
                } else {
                    x = st + 1;
                }
            }
        }
    }
    let which = if cn > an { "cut" } else if an > 0 { "reply" } else if cut { "more" } else { "" };
    (which, a, c, m, tb, im)
}
/// kit.ps1's Omp-Window M: omp's models.db (sqlite3), else Model-Size's guess
fn omp_window(m: &[u8]) -> B {
    let od = match std::env::var_os("PI_CODING_AGENT_DIR").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".omp/agent"),
    };
    let db = od.join("models.db");
    let (prov, id) = match m.iter().position(|&c| c == b'/') {
        Some(i) => (&m[..i], &m[i + 1..]),
        None => (m, m),
    };
    let mut w = B::new();
    if db.exists() && in_path("sqlite3").is_some() && !m.contains(&b'\'') {
        let q = cat(&[b"select json_extract(m.value,'$.contextWindow') from model_cache, json_each(models) m where (provider_id = '", prov, b"' or provider_id like '", prov, b":%') and json_extract(m.value,'$.id') = '", id, b"' limit 1"]);
        let u = cat(&[b"file:", &pb(&db).iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect::<B>(), b"?mode=ro"]);
        w = Command::new("sqlite3").arg("-readonly").arg(s(&u)).arg(s(&q)).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout.trim_ascii().to_vec()).unwrap_or_default();
    }
    if !w.is_empty() && w.iter().all(u8::is_ascii_digit) {
        return w;
    }
    // Model-Size (-match: case not minded)
    let l = id.to_ascii_lowercase();
    if l.ends_with(b"[1m]") || [&b"opus-5"[..], b"opus-4-7", b"opus-4-8", b"sonnet-5", b"fable", b"mythos", b"haiku-5"].iter().any(|x| index_of(&l, x).is_some()) {
        return b"1000000".to_vec();
    }
    if l.starts_with(b"claude-") || l.starts_with(b"anthropic/") {
        return b"200000".to_vec();
    }
    B::new()
}
/// kit.ps1's Omp-Ctx '' '' F as Handoff-Ctx reads it: (used, window, pct) when all three are there
fn omp_ctx(f: &Path) -> Option<(i64, i64, i64)> {
    let (u, w, _) = omp_nums(f);
    let (u, w): (i64, i64) = (s(&u).parse().ok()?, s(&w).parse().ok()?);
    if w <= 0 {
        return None;
    }
    Some((u, w, ((u * 100 + w / 2) / w).min(100)))
}
/// OMP_DIR: PI_CODING_AGENT_DIR, else ~/.omp/agent
fn omp_dir() -> B {
    match std::env::var_os("PI_CODING_AGENT_DIR").filter(|v| !v.is_empty()) {
        Some(v) => v.into_encoded_bytes(),
        None => cat(&[&env("HOME"), b"/.omp/agent"]),
    }
}
/// kit context's line for an omp session (ctx_json of omp_nums; ctx_detail.rs's too)
pub(crate) fn omp_ctx_json(f: &Path) -> B {
    let (u, w, m) = omp_nums(f);
    ctx_json(b"omp", &u, &w, b"session", &m, None)
}
/// an omp session's numbers (omp_ctx, kit context --tool omp): used, window (either empty: not known), its model; its last
/// finished reply, the last compaction, the last model change, and like omp's own footer what came after that reply (its text at
/// about 4 bytes a token, each image about 1600 tokens)
fn omp_nums(f: &Path) -> (B, B, B) {
    let lim: u64 = s(&env("KIT_CTX_TAIL")).parse().unwrap_or(8388608);
    let mut sc = omp_scan(f, lim);
    if sc.0 == "more" {
        sc = omp_scan(f, 0);
    }
    let (which, a, c, mc, tb, im) = sc;
    let mut m = ps_str(b"model", &mc);
    if !a.is_empty() && m.is_empty() {
        m = cat(&[&ps_str(b"provider", &a), b"/", &ps_str(b"model", &a)]);
    }
    let w = if m.is_empty() { B::new() } else { omp_window(&m) };
    let u: B = if which == "cut" {
        ps_num(b"tokensAfter", &c)
    } else if a.is_empty() {
        B::new()
    } else {
        let mut u = ps_num(b"promptTokens", ps_after(b"contextSnapshot", &a));
        if u.is_empty() {
            let t = ps_after(b"usage", &a);
            let sum: i64 = [&b"input"[..], b"cacheRead", b"cacheWrite"].iter().map(|k| s(&ps_num(k, t)).parse::<i64>().unwrap_or(0)).sum();
            u = sum.to_string().into_bytes();
        }
        let rm = ps_num(b"historyRewriteTokensRemoved", &a);
        let mut v: i64 = s(&u).parse().unwrap_or(0);
        if !rm.is_empty() {
            v = (v - s(&rm).parse::<i64>().unwrap_or(0)).max(0);
        }
        (v + tb / 4 + im * 1600).to_string().into_bytes()
    };
    (u, w, m)
}
/// find DIR -name 'handoff-*' -mtime +DAYS -exec rm -f {} +
fn old_marks(d: &Path, days: u64) {
    let Ok(r) = crate::nf::read_dir(d) else { return };
    let now = std::time::SystemTime::now();
    for e in r.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            old_marks(&e.path(), days);
            continue;
        }
        let age = m.modified().ok().and_then(|t| now.duration_since(t).ok()).map_or(0, |a| a.as_secs() / 86400);
        if e.file_name().as_encoded_bytes().starts_with(b"handoff-") && age > days {
            let _ = crate::nf::remove_file(e.path());
        }
    }
}
/// ctx_scan FILE 'index($0, "\"token_count\"") && index($0, "\"last_token_usage\"") { t = $0 } END { print t }' (the last 8 MB)
fn ctx_scan_last(f: &Path) -> B {
    use std::io::{Seek, SeekFrom};
    let lim: u64 = s(&env("KIT_CTX_TAIL")).parse().unwrap_or(8388608);
    let Ok(mut h) = crate::nf::File::open(f) else { return B::new() };
    let size = h.metadata().map(|m| m.len()).unwrap_or(0);
    if lim > 0 && size > lim {
        let _ = h.seek(SeekFrom::Start(size - lim));
    }
    let mut b = B::new();
    let _ = h.read_to_end(&mut b);
    lines(&b).filter(|l| index_of(l, b"\"token_count\"").is_some() && index_of(l, b"\"last_token_usage\"").is_some()).last().map(|l| l.to_vec()).unwrap_or_default()
}
/// codex_pct USED WINDOW : Codex's own "% context left" as % used (12000 tokens its baseline)
fn codex_pct(u: i64, w: i64) -> i64 {
    let b = 12000;
    if w <= b {
        return 100;
    }
    let e = w - b;
    let used = if u > b { u - b } else { 0 };
    let rem = if e > used { e - used } else { 0 };
    100 - (rem * 100 + e / 2) / e
}

/// card_nudge : the user's own words in a kit tab, once an hour: a new thing gets its own card
/// the words after a leading "HH:MM " (a kit wake's time)
fn no_hhmm(p: &[u8]) -> &[u8] {
    match p.iter().position(|&c| c == b' ') {
        Some(i) if (4..=5).contains(&i) && p[i - 3] == b':' && p[..i].iter().filter(|c| c.is_ascii_digit()).count() == i - 1 => &p[i + 1..],
        _ => p,
    }
}

/// (#1272) PROMPT is his own words: not another cell's, kit's, a background task's, nor a slash command (kit sends /clear). Kit's
/// come as typed when no cell sends them (the patrol): all but a few start "HH:MM " (sh.rs stamped), so any that does is taken
/// as kit's; kit tab wake's end "（… 叫醒）". A phone's picture comes as its path, /Users/…/phone-….jpg: his
pub(crate) fn typed(p: &[u8]) -> bool {
    let p = p.trim_ascii();
    if no_hhmm(p).len() != p.len() || p.ends_with(" 叫醒）".as_bytes()) {
        return false;
    }
    let not = ["<", "（", "[#", "[無卡]", "[你的回答]", "[Request interrupted", "kit:", "kit：", "kit 剛從", "Another Claude session sent", "This session is being continued", "Caveat:"];
    let slash = p.first() == Some(&b'/') && !p[1..].iter().take_while(|c| !c.is_ascii_whitespace()).any(|&c| c == b'/' || c == b'\\');
    !p.is_empty() && !slash && (p.starts_with(b"<pasted_content") || !not.iter().any(|x| p.starts_with(x.as_bytes())))
}

fn card_nudge(inp: &[u8], sh: &Sh) -> B {
    let id = env("HC_TERMINAL_ID");
    if id.is_empty() || id[0] == b'.' || id[0] == b'-' || !id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
        return B::new();
    }
    let pr = str_of(b"prompt", inp);
    // (#377 痛點 7: kit's wakes; #693: another cell's message is not the user typing either)
    if !typed(&pr) {
        return B::new();
    }
    if !sh.tab_dir(&id).join("tab.tsv").is_file() {
        return B::new();
    }
    let now = sh.now();
    let m = sh.tab_get(&id, b"cardnudge");
    if digits(&m) && now - (n(&m) as i64) < 3600 {
        return B::new();
    }
    if !sh.tab_set(&id, b"cardnudge", now.to_string().as_bytes()) {
        return B::new();
    }
    "kit: the user just typed this. If it is a new problem or a new thing to do, open a card for it first (kit task new \"…\" --channel <channel>) instead of adding it to a card about something else: one card for one thing. If it belongs to a card you are on, go on.".as_bytes().to_vec()
}

/// json_unq RAW : the text of a JSON string (\uXXXX: the ASCII ones; others left as they are)
fn json_unq(r: &[u8]) -> B {
    let k = r.iter().take_while(|&&c| aws(c)).count();
    let mut s = if r.get(k) == Some(&b'"') { &r[k + 1..] } else { r };
    let e = s.len() - s.iter().rev().take_while(|&&c| aws(c)).count();
    if e > 0 && s[e - 1] == b'"' {
        s = &s[..e - 1];
    }
    let (mut o, mut i) = (B::new(), 0);
    while let Some(b) = s[i..].iter().position(|&c| c == b'\\') {
        o.extend_from_slice(&s[i..i + b]);
        let x = i + b;
        let c = s.get(x + 1).copied();
        match c {
            Some(b'n') => o.push(b'\n'),
            Some(b't') => o.push(b'\t'),
            Some(b'r') => o.push(b'\r'),
            Some(b'u') => {
                let h: B = s[(x + 2).min(s.len())..(x + 6).min(s.len())].iter().map(|c| c.to_ascii_lowercase()).collect();
                let mut v: i64 = 0;
                for k in 0..4 {
                    let d = h.get(k).and_then(|c| b"0123456789abcdef".iter().position(|x| x == c)).map_or(-1, |p| p as i64);
                    v = v * 16 + d;
                }
                if (32..127).contains(&v) {
                    o.push(v as u8);
                } else {
                    o.extend_from_slice(b"\\u");
                    o.extend_from_slice(&h);
                }
                i = (x + 6).min(s.len());
                continue;
            }
            Some(c) => o.push(c),
            None => {}
        }
        i = (x + 2).min(s.len());
    }
    o.extend_from_slice(&s[i..]);
    o
}

/// card_hc : each hc message in the prompt naming a card ([#ch #N] ...) kept on card N (kit task say --kind hc, in the background)
fn card_hc(inp: &[u8], sh: &Sh, top: &mut Top) {
    if index_of(inp, b"<hc from=\\\"").is_none() {
        return;
    }
    let raw = leaves(inp).into_iter().find(|(k, _)| k.len() == 1 && k[0] == b"prompt").map(|x| x.1).unwrap_or_default();
    let pr = json_unq(&raw);
    // here_tab: H_TAB (KIT_TAB, HC_TERMINAL_ID, a parent's), none when it is not a tab's name
    let mut t = env("KIT_TAB");
    if t.is_empty() {
        t = env("HC_TERMINAL_ID");
    }
    if t.is_empty() {
        t = top.get();
    }
    let name = |t: &[u8]| !t.is_empty() && t[0] != b'.' && t[0] != b'-' && t.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    if !far_tab(&t) && !name(&t) {
        return;
    }
    let me = if !env("KIT_TASKS_HERE").is_empty() || sh.office_get("tasks").is_empty() { B::new() } else { sh.office_get("machine") };
    let sep = b"<hc from=\"";
    let mut recs: Vec<&[u8]> = Vec::new();
    let mut i = 0;
    while let Some(x) = index_of(&pr[i..], sep) {
        recs.push(&pr[i..i + x]);
        i += x + sep.len();
    }
    recs.push(&pr[i..]);
    for r in recs.into_iter().skip(1) {
        let f = &r[..r.iter().position(|&c| c == b'"').unwrap_or(r.len())];
        let mut b: &[u8] = r.iter().position(|&c| c == b'>').map_or(r, |g| &r[g + 1..]);
        if let Some(e) = index_of(b, b"</hc>") {
            b = &b[..e];
        }
        let mut bb = B::new();
        let mut k = 0;
        while k < b.len() {
            if matches!(b[k], b'\t' | b'\r' | b'\n') {
                while k < b.len() && matches!(b[k], b'\t' | b'\r' | b'\n') {
                    k += 1;
                }
                bb.push(b' ');
            } else {
                bb.push(b[k]);
                k += 1;
            }
        }
        while bb.last() == Some(&b' ') {
            bb.pop();
        }
        if f.is_empty() || !f.iter().all(|&c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)) {
            continue;
        }
        // ^\[#[^] ]+ #[0-9]+\]
        let Some(m) = card_tag(&bb) else { continue };
        let tag = &bb[..m];
        let sp = (0..tag.len().saturating_sub(1)).rev().find(|&q| tag[q] == b' ' && tag[q + 1] == b'#').unwrap();
        let num = &tag[sp + 2..tag.len() - 1];
        let w = &crate::sh::office_cut(&bb, 1400); // (not a character cut in two: --json stays UTF-8)
        let to = if f.contains(&b'/') || me.is_empty() { f.to_vec() } else { cat(&[&me, b"/", f]) };
        let _ = kit_cmd(&[b"task", b"say", num, b"--kind", b"hc", b"--to", &to, b"--", w]).spawn();
    }
}
/// match(b, /^\[#[^] ]+ #[0-9]+\]/): its length
pub(crate) fn card_tag(b: &[u8]) -> Option<usize> {
    if !b.starts_with(b"[#") {
        return None;
    }
    let c = b[2..].iter().take_while(|&&c| c != b']' && c != b' ').count();
    if c == 0 {
        return None;
    }
    let mut q = 2 + c;
    if b.get(q) != Some(&b' ') || b.get(q + 1) != Some(&b'#') {
        return None;
    }
    q += 2;
    let d = b[q..].iter().take_while(|c| c.is_ascii_digit()).count();
    if d == 0 || b.get(q + d) != Some(&b']') {
        return None;
    }
    Some(q + d + 1)
}

/// kit handoff-hook : Claude's (and Codex's) UserPromptSubmit: the context nearly full, a new thing's card, as one context
pub fn handoff_main() -> i32 {
    crate::sh::json_out(true); // (Windows: its JSON ends in LF, as kit.ps1's)
    let inp = chomp(stdin_all());
    let kit = Kit::from_env();
    let ctx = kit.conf.join("ctx");
    let sh = Sh::new(kit.conf.clone());
    let mut top = Top(None);
    herdr_state("working", &mut top);
    let mut t = match handoff_nums(&inp, &ctx) {
        Some((u, w, pct)) => format!("kit: this conversation's context is {pct}% full ({}k of {}k tokens). Before the next step: write or update HANDOFF.md in the project folder (what is done, what is next, open questions, how to check it), run kit note with where you are and what is next, and tell the user, in their language, that the context is nearly full: a new session can carry on from HANDOFF.md and kit note --history, or they can /compact. Then go on with what the user asked.", u / 1000, w / 1000).into_bytes(),
        _ => B::new(),
    };
    let nd = card_nudge(&inp, &sh);
    if !t.is_empty() && !nd.is_empty() {
        t.push(b' ');
    }
    t.extend_from_slice(&nd);
    // (#927) a message that gives an action another model or account is set for
    // (read as JSON: another cell's message is in <hc from="…">, whose quotes str_of ends at)
    let (id, pr) = (env("HC_TERMINAL_ID"), crate::hook::json_unq(&crate::hook::json_at(&inp, &[b"prompt"])));
    let m = crate::claude_task::at_prompt(&sh, &id, no_hhmm(&pr));
    // (#1272) when he last typed here: its questions go on top of 等你 (kit status --json's claude_tabs, talked)
    // (a claude -p run in the cell has its HC_TERMINAL_ID, another conversation: not him)
    let (own, now) = (sh.tab_get(&id, b"session"), str_of(b"session_id", &inp));
    if crate::agents::tab_bad(&id).is_none() && (own.is_empty() || now.is_empty() || own == now) && typed(&pr) {
        sh.tab_set(&id, b"typed", sh.now().to_string().as_bytes());
    }
    if !t.is_empty() && !m.is_empty() {
        t.push(b' ');
    }
    t.extend_from_slice(&m);
    card_hc(&inp, &sh, &mut top);
    if !t.is_empty() {
        put(false, &cat(&[b"{\"hookSpecificOutput\":{\"hookEventName\":\"UserPromptSubmit\",\"additionalContext\":", &json_s(&t), b"}}\n"]));
    }
    0
}

// ---------- kit context --pid (Claude with kit's status line), kit note --pid --json: what the Kit panel asks for each agent ----------

/// agent_guess's tool: TOOL, else from the process's command (claude|codex|omp)
pub(crate) fn guess_tool(pid: &[u8]) -> B {
    #[cfg(windows)]
    let a = crate::sh::ps_table().into_iter().find(|x| x.0.to_string().as_bytes() == pid).map_or(B::new(), |x| cat(&[&x.2, b" ", &x.3]));
    #[cfg(unix)]
    let a = cmd_out("ps", &["-o", "args=", "-p", &s(pid)]).unwrap_or_default();
    let w: Vec<&[u8]> = a.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).collect();
    let w1 = w.first().copied().unwrap_or(b"");
    let x = cat(&[&w1[w1.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..], b":", w.get(1).copied().unwrap_or(b"")]);
    let after = |t: &[u8]| x.iter().position(|&c| c == b':').is_some_and(|i| index_of(&x[i..], t).is_some());
    for t in Llm::ALL.map(Llm::bytes) {
        if x.starts_with(t) || after(t) {
            return t.to_vec();
        }
    }
    B::new()
}
/// other_user PID (Windows: none, as ps and id there gave nothing; kit add's tell skips no tab for it)
#[cfg(windows)]
pub(crate) fn other_user(_: &[u8]) -> B {
    B::new()
}
#[cfg(unix)]
struct UserProc {
    user: B,
    pid: B,
    ppid: B,
    comm: B,
}
#[cfg(unix)]
fn user_procs() -> Vec<UserProc> {
    let o = cmd_out("ps", &["-A", "-o", "user=", "-o", "pid=", "-o", "ppid=", "-o", "comm="]).unwrap_or_default();
    let w = |l: &[u8]| -> Vec<B> { l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect() };
    o.split(|&c| c == b'\n')
        .map(w)
        .filter(|f| f.len() >= 3 && digits(&f[1]))
        .map(|f| UserProc { user: f[0].clone(), pid: f[1].clone(), ppid: f[2].clone(), comm: f.get(3).cloned().unwrap_or_default() })
        .collect()
}
/// PID is TOP, or under it (64 levels at most)
#[cfg(unix)]
fn is_under(t: &[UserProc], pid: &[u8], top: &[u8]) -> bool {
    let mut y = pid.to_vec();
    for _ in 0..64 {
        match t.iter().find(|z| z.pid == y) {
            Some(z) if y != top => y = z.ppid.clone(),
            _ => break,
        }
    }
    y == top
}
/// other_user PID : the user of a process under PID that is not this one (ps itself may run as root on macOS: not counted, nor
/// one ending, which macOS shows as "(ps)")
#[cfg(unix)]
pub(crate) fn other_user(top: &[u8]) -> B {
    other_in(user_procs(), &cmd_out("id", &["-un"]).unwrap_or_default(), top)
}
/// ... of what ps said. What this user's own agent started is not the agent (macOS's top is root's: one in the background
/// made the whole cell "root", its Kit and context unseen)
#[cfg(unix)]
fn other_in(mut t: Vec<UserProc>, me: &[u8], top: &[u8]) -> B {
    t.retain(|x| !(x.comm == b"ps" || x.comm.ends_with(b"/ps") || (x.comm.starts_with(b"(") && x.comm.ends_with(b")"))));
    let mine: Vec<&B> = t.iter().filter(|x| x.user == me && is_agent(&x.comm) && is_under(&t, &x.pid, top)).map(|x| &x.pid).collect();
    let its = |p: &B| mine.iter().any(|m| is_under(&t, p, m));
    t.iter().find(|x| x.pid != top && x.user != me && is_under(&t, &x.pid, top) && !its(&x.pid)).map_or(B::new(), |x| x.user.clone())
}
#[cfg(unix)]
fn is_agent(comm: &[u8]) -> bool {
    comm.rsplit(|&c| c == b'/').next().and_then(Llm::of).is_some()
}
/// other_agent PID USER : USER's claude / codex / omp process under PID (the agent of a sudo -i), if any
#[cfg(unix)]
fn other_agent(top: &[u8], who: &[u8]) -> Option<B> {
    let t = user_procs();
    t.iter().find(|x| x.user == who && is_agent(&x.comm) && is_under(&t, &x.pid, top)).map(|x| x.pid.clone())
}
fn alive(p: &[u8]) -> bool {
    if cfg!(windows) {
        return crate::pending::alive(p); // (no kill there: kit.ps1's Proc-Alive)
    }
    Command::new("kill").arg("-0").arg(s(p)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|x| x.success())
}
/// claude_parked PID : the worker of the background job a front end shows, else PID
pub(crate) fn claude_parked(pid: &[u8]) -> B {
    let d = claude_dir().join("sessions");
    let j = crate::nf::read(d.join(format!("{}.json", s(pid)))).map(|x| str_of(b"parkedJobId", &chomp(x))).unwrap_or_default();
    if j.is_empty() || !j.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-') {
        return pid.to_vec();
    }
    let mut fs: Vec<PathBuf> = crate::nf::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    fs.sort();
    for f in fs {
        let Ok(x) = crate::nf::read(&f) else { continue };
        let hit = x.split(|&c| c == b'\n').any(|l| (0..l.len()).any(|i| gkey_at(l, i, b"jobId").is_some_and(|q| l[q..].starts_with(&cat(&[b"\"", &j, b"\""])))));
        if !hit {
            continue;
        }
        let w = pb(&f.with_extension(""));
        let w = w[w.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..].to_vec();
        let up = if cfg!(windows) { crate::pending::alive(&w) } else { cmd_out("ps", &["-p", &s(&w)]).is_some() };
        return if digits(&w) && up { w } else { pid.to_vec() };
    }
    pid.to_vec()
}
/// ctx_scan FILE (the last BYTES): its lines, and whether it was cut
pub(crate) fn tail_lines(f: &Path, lim: u64) -> (B, bool) {
    use std::io::{Seek, SeekFrom};
    let Ok(mut h) = crate::nf::File::open(f) else { return (B::new(), false) };
    let size = h.metadata().map(|m| m.len()).unwrap_or(0);
    let cut = lim > 0 && size > lim;
    if cut {
        let _ = h.seek(SeekFrom::Start(size - lim));
    }
    let mut b = B::new();
    let _ = h.read_to_end(&mut b);
    (b, cut)
}
/// claude_limit TRANSCRIPT : "UNTIL KIND" when that Claude stopped at its usage limit
fn claude_limit(t: &[u8]) -> Option<(B, B)> {
    let f = p(t);
    if t.is_empty() || !f.is_file() {
        return None;
    }
    let (b, _) = tail_lines(&f, 1048576);
    let (mut l, mut ln, mut an) = (&b""[..], 0, 0);
    for (i, x) in lines(&b).enumerate() {
        if index_of(x, b"\"apiError\":\"usage_limit_reached\"").is_some() {
            l = x;
            ln = i + 1;
            continue;
        }
        if index_of(x, b"\"isMeta\":true").is_some() {
            continue;
        }
        if index_of(x, b"\"type\":\"assistant\"").is_some() || index_of(x, b"\"type\":\"user\"").is_some() {
            an = i + 1;
        }
    }
    if ln == 0 || ln < an {
        return None;
    }
    let (mut q, mut r) = (0, None);
    while let Some(i) = index_of(&l[q..], b"\"resetsAt\":") {
        let v = &l[q + i + 11..];
        let d = v.iter().take_while(|c| c.is_ascii_digit()).count();
        if d > 0 {
            r = Some(v[..d].to_vec());
            break;
        }
        q += i + 1;
    }
    let r = r?;
    let mut k = b"limit".to_vec();
    let mut q = 0;
    while let Some(j) = index_of(&l[q..], b"\"rateLimitType\":\"") {
        let v = &l[q + j + 17..];
        let n = v.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
        if n > 0 && v.get(n) == Some(&b'"') {
            k = v[..n].to_vec();
            break;
        }
        q += j + 1;
    }
    Some((r, k))
}
/// ctx_json TOOL USED WINDOW SOURCE MODEL (LIMIT)
pub(crate) fn ctx_json(tool: &[u8], u: &[u8], w: &[u8], src: &[u8], m: &[u8], lim: Option<(B, B)>) -> B {
    let mut pct = b"null".to_vec();
    if !u.is_empty() && !w.is_empty() && n(w) > 0.0 {
        let (uu, ww) = (n(u) as i64, n(w) as i64);
        pct = ((uu * 100 + ww / 2) / ww).min(100).to_string().into_bytes();
    }
    let nl = |x: &[u8]| if x.is_empty() { b"null".to_vec() } else { x.to_vec() };
    let l = lim.map_or(B::new(), |(r, k)| cat(&[b", \"limit\": {\"until\": ", &r, b"000, \"kind\": ", &json_s(&k), b"}"]));
    cat(&[b"{\"tool\": ", &json_s(tool), b", \"used\": ", &nl(u), b", \"window\": ", &nl(w), b", \"pct\": ", &pct, b", \"source\": ", &json_s(src), b", \"model\": ", &json_s(m), &l, b"}\n"])
}

/// ctx_read FILE AWK (CTX_TAIL, all of it when that part had nothing): the lines read and whether cut
fn ctx_read_lines(f: &Path, more: impl Fn(&[u8], bool) -> bool) -> (B, bool) {
    let lim: u64 = s(&env("KIT_CTX_TAIL")).parse().unwrap_or(8388608);
    let (b, cut) = tail_lines(f, lim);
    if more(&b, cut) {
        tail_lines(f, 0)
    } else {
        (b, cut)
    }
}
/// unjs : a JSON string's text as it is (\\ \" \/)
pub(crate) fn unjs(x: &[u8]) -> B {
    let rep = |v: B, a: &[u8], b: &[u8]| -> B {
        let mut o = B::new();
        let mut i = 0;
        while i < v.len() {
            if v[i..].starts_with(a) {
                o.extend_from_slice(b);
                i += a.len();
            } else {
                o.push(v[i]);
                i += 1;
            }
        }
        o
    };
    rep(rep(rep(x.to_vec(), b"\\\\", b"\\"), b"\\\"", b"\""), b"\\/", b"/")
}
/// CLAUDE_LAST_AWK over LINES (cut: its first line skipped)
fn claude_last_of(b: &[u8], cut: bool) -> (B, B, B) {
    let (mut a, mut c, mut an, mut cn) = (&b""[..], &b""[..], 0, 0);
    for (i, l) in lines(b).enumerate() {
        if cut && i == 0 {
            continue;
        }
        if index_of(l, b"\"type\":\"assistant\"").is_some() && index_of(l, b"\"usage\"").is_some() && index_of(l, b"\"model\":\"<synthetic>\"").is_none() {
            a = l;
            an = i + 1;
        }
        if index_of(l, b"\"compact_boundary\"").is_some() {
            c = l;
            cn = i + 1;
        }
    }
    let w: &[u8] = if cn > an { b"cut" } else if an > 0 { b"reply" } else if cut { b"more" } else { b"" };
    (w.to_vec(), a.to_vec(), c.to_vec())
}
/// the first "K":<digits or .> (match(s, /"K":[0-9.]+/))
pub(crate) fn num_after(s: &[u8], k: &[u8], dot: bool) -> Option<B> {
    let pat = cat(&[b"\"", k, b"\":"]);
    let mut q = 0;
    while let Some(i) = index_of(&s[q..], &pat) {
        let v = &s[q + i + pat.len()..];
        let n = v.iter().take_while(|c| c.is_ascii_digit() || (dot && **c == b'.')).count();
        if n > 0 {
            return Some(v[..n].to_vec());
        }
        q += i + 1;
    }
    None
}
/// CODEX_LIMIT_AWK over the last 1 MB : "UNTIL KIND" when that Codex stopped at its plan's limit
fn codex_limit(f: &Path) -> Option<(B, B)> {
    let (b, _) = tail_lines(f, 1048576);
    let (mut l, mut ln, mut an) = (&b""[..], 0, 0);
    for (i, x) in lines(&b).enumerate() {
        if index_of(x, b"\"rate_limits\":{").is_some() {
            let reached = index_of(x, b"\"rate_limit_reached_type\":\"rate_limit_reached\"").is_some() || {
                let pat = b"\"rate_limit_reached_type\":\"";
                let mut q = 0;
                let mut hit = false;
                while let Some(j) = index_of(&x[q..], pat) {
                    let v = &x[q + j + pat.len()..];
                    let n = v.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'_').count();
                    if v[..n].ends_with(b"usage_limit_reached") && v.get(n) == Some(&b'"') {
                        hit = true;
                        break;
                    }
                    q += j + 1;
                }
                hit
            };
            if reached {
                l = x;
                ln = i + 1;
            } else {
                an = i + 1;
            }
            continue;
        }
        if index_of(x, b"\"type\":\"task_started\"").is_some() || index_of(x, b"\"type\":\"user_message\"").is_some() {
            an = i + 1;
        }
    }
    if ln == 0 || ln < an {
        return None;
    }
    let r = &l[index_of(l, b"\"rate_limits\":{")?..];
    let (mut bp, mut bt, mut bm) = (-1.0f64, B::new(), 0.0f64);
    for w in [&b"primary"[..], b"secondary"] {
        let k = cat(&[b"\"", w, b"\":{"]);
        let Some(p) = index_of(r, &k) else { continue };
        let mut o = &r[p + k.len()..];
        if let Some(e) = o.iter().position(|&c| c == b'}') {
            o = &o[..e];
        }
        let Some(t) = num_after(o, b"resets_at", false) else { continue };
        let pc = num_after(o, b"used_percent", true).map_or(0.0, |v| crate::awk::num(&v));
        let mi = num_after(o, b"window_minutes", false).map_or(0.0, |v| crate::awk::num(&v));
        if pc > bp || (pc == bp && crate::awk::num(&t) > crate::awk::num(&bt)) {
            bp = pc;
            bt = t;
            bm = mi;
        }
    }
    if bp < 0.0 {
        return None;
    }
    let k: &[u8] = if bm == 300.0 { b"five_hour" } else if bm == 10080.0 { b"seven_day" } else if (40000.0..=45000.0).contains(&bm) { b"monthly" } else { b"limit" };
    Some((bt, k.to_vec()))
}
fn codex_dir() -> PathBuf {
    match std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"),
    }
}
/// codex_rollout DIR PID : the rollout that Codex has open, else the newest started in DIR (7 days, 40 at most)
pub(crate) fn codex_rollout(dir: &[u8], pid: &[u8]) -> Option<PathBuf> {
    let sd = codex_dir().join("sessions");
    if !sd.is_dir() {
        return None;
    }
    // grep -m 1 '/sessions/.*/rollout-[^/]*\.jsonl$'
    let is_ro = |l: &[u8]| {
        let base = &l[l.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..];
        base.len() < l.len() && base.starts_with(b"rollout-") && base.ends_with(b".jsonl") && index_of(&l[..l.len() - base.len() - 1], b"/sessions/").is_some()
    };
    if digits(pid) {
        let fd = PathBuf::from(format!("/proc/{}/fd", s(pid)));
        let open: Vec<B> = if fd.is_dir() {
            let mut v: Vec<PathBuf> = crate::nf::read_dir(&fd).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
            v.sort();
            v.iter().filter_map(|x| std::fs::read_link(x).ok()).map(|x| pb(&x)).collect()
        } else if in_path("lsof").is_some() {
            cmd_out("lsof", &["-n", "-P", "-b", "-w", "-a", "-p", &s(pid), "-d", "^txt,^mem", "-Fn"]).unwrap_or_default().split(|&c| c == b'\n').filter_map(|l| l.strip_prefix(b"n").map(|x| x.to_vec())).collect()
        } else {
            Vec::new()
        };
        if let Some(f) = open.iter().find(|l| is_ro(l)) {
            let f = p(f);
            if f.is_file() {
                return Some(f);
            }
        }
    }
    if dir.is_empty() {
        return None;
    }
    let want = cat(&[b"\"cwd\":", &json_s(dir)]);
    let mut fs: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let now = std::time::SystemTime::now();
    let mut stack = vec![sd];
    while let Some(d) = stack.pop() {
        let Ok(r) = crate::nf::read_dir(&d) else { continue };
        for e in r.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let path = e.path();
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                let nm = e.file_name().into_encoded_bytes();
                let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
                let age = now.duration_since(m).map_or(0, |a| a.as_secs() / 86400);
                if nm.starts_with(b"rollout-") && nm.ends_with(b".jsonl") && age < 7 {
                    fs.push((m, path));
                }
            }
        }
    }
    fs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, f) in fs.into_iter().take(40) {
        let (b, _) = tail_lines(&f, 0);
        let first = b.split(|&c| c == b'\n').next().unwrap_or(b"");
        if index_of(first, &want).is_some() {
            return Some(f);
        }
    }
    None
}
/// codex_ctx DIR PID
pub(crate) fn codex_ctx(dir: &[u8], pid: &[u8]) -> B {
    let Some(f) = codex_rollout(dir, pid) else { return ctx_json(b"codex", b"", b"", b"", b"", None) };
    let scan = |b: &[u8], cut: bool| -> (bool, B, B) {
        let (mut t, mut c) = (&b""[..], &b""[..]);
        for (i, l) in lines(b).enumerate() {
            if cut && i == 0 {
                continue;
            }
            if index_of(l, b"\"token_count\"").is_some() && index_of(l, b"\"last_token_usage\"").is_some() {
                t = l;
            }
            if index_of(l, b"\"turn_context\"").is_some() {
                c = l;
            }
        }
        ((t.is_empty() || c.is_empty()) && cut, t.to_vec(), c.to_vec())
    };
    let (b, cut) = ctx_read_lines(&f, |b, cut| scan(b, cut).0);
    let (_, line, c) = scan(&b, cut);
    let m = str_of(b"model", &c);
    let lim = codex_limit(&f);
    if line.is_empty() {
        return ctx_json(b"codex", b"", b"", b"rollout", &m, lim);
    }
    let u = num_of(b"total_tokens", &after_key(b"last_token_usage", &line));
    let w = num_of(b"model_context_window", &line);
    let mut o = ctx_json(b"codex", &u, &w, b"rollout", &m, lim.clone());
    if !u.is_empty() && !w.is_empty() {
        let pc = codex_pct(n(&u) as i64, n(&w) as i64).min(100).to_string();
        let l = lim.map_or(B::new(), |(r, k)| cat(&[b", \"limit\": {\"until\": ", &r, b"000, \"kind\": ", &json_s(&k), b"}"]));
        o = cat(&[b"{\"tool\": \"codex\", \"used\": ", &u, b", \"window\": ", &w, b", \"pct\": ", pc.as_bytes(), b", \"source\": \"rollout\", \"model\": ", &json_s(&m), &l, b"}\n"]);
    }
    o
}
/// kit.ps1's Claude-Record: the file the status line keeps for that Claude (none: no such file); on Windows also one of a
/// process up to 3 levels under it (the pane's process may be a shell or cmd.exe that started Claude)
pub(crate) fn claude_record(pid: &[u8]) -> Option<PathBuf> {
    claude_record_in(&Kit::from_env().conf, pid)
}
/// the same, kit's folder CONF
pub(crate) fn claude_record_in(conf: &Path, pid: &[u8]) -> Option<PathBuf> {
    let ctx = conf.join("ctx");
    let f = ctx.join(format!("claude-{}.json", s(pid)));
    if f.is_file() || pid.is_empty() {
        return Some(f).filter(|f| f.is_file());
    }
    #[cfg(windows)]
    {
        let any = crate::nf::read_dir(&ctx).is_ok_and(|r| r.flatten().any(|e| e.file_name().to_string_lossy().starts_with("claude-") && e.file_name().to_string_lossy().ends_with(".json")));
        if !any {
            return None;
        }
        under_3(pid, |k| Some(ctx.join(format!("claude-{k}.json"))).filter(|f| f.is_file()))
    }
    #[cfg(unix)]
    None
}
/// Windows: F's first answer for a process up to 3 levels under PID, the nearest first (the pane's process may be a shell or
/// the cmd.exe of kit.cmd, the agent under it)
#[cfg(windows)]
pub(crate) fn under_3<T>(pid: &[u8], f: impl Fn(u32) -> Option<T>) -> Option<T> {
    let t = crate::os::procs();
    let mut level: Vec<u32> = s(pid).parse().into_iter().collect();
    for _ in 0..3 {
        let mut next = Vec::new();
        for &q in &level {
            for &(k, pp, _) in &t {
                if pp != q || k == q {
                    continue;
                }
                if let Some(x) = f(k) {
                    return Some(x);
                }
                next.push(k);
            }
        }
        level = next;
    }
    None
}
/// Claude names a folder's projects/<it>: each character but A-Za-z0-9 a - (kit.ps1: each UTF-16 unit, as Claude Code)
pub(crate) fn claude_mangle(d: &[u8]) -> B {
    let mut o = B::new();
    for c in String::from_utf8_lossy(d).chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c as u8);
        } else {
            o.extend(std::iter::repeat_n(b'-', c.len_utf16()));
        }
    }
    o
}
fn sid_ok(x: &[u8]) -> bool {
    !x.is_empty() && x.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}
/// kit.ps1's Claude-Session: (id, folder, transcript) of the Claude Code in PID, the id checked: what the status line kept;
/// else ~/.claude/sessions/<pid>.json (older Claude Code); else the daemon's roster (only pid / replPid / sessionId / cwd are
/// read: it holds tokens too); else the newest transcript of its folder changed since it started
pub(crate) fn claude_session(pid: &[u8], dir: &[u8]) -> Option<(B, B, B)> {
    let (mut sid, mut cwd, mut tp) = (B::new(), B::new(), B::new());
    if let Some(f) = claude_record(pid) {
        let j = crate::nf::read(&f).unwrap_or_default();
        sid = str_of(b"session", &j);
        cwd = unjs(&str_of(b"cwd", &j));
        tp = unjs(&str_of(b"transcript", &j));
    }
    let cd = crate::ctx_detail::claude_home();
    let sf = p(&crate::ctx_detail::join(&crate::ctx_detail::join(&cd, b"sessions"), &cat(&[pid, b".json"])));
    if sid.is_empty() && sf.is_file() {
        let j = crate::nf::read(&sf).unwrap_or_default();
        sid = str_of(b"sessionId", &j);
        cwd = unjs(&str_of(b"cwd", &j));
    }
    let rf = p(&crate::ctx_detail::join(&crate::ctx_detail::join(&cd, b"daemon"), b"roster.json"));
    if sid.is_empty() && rf.is_file() {
        sid.clear();
        cwd.clear();
        let mut w: Vec<(B, Vec<(B, B)>)> = Vec::new();
        for (k, v) in crate::sh::leaves(&crate::nf::read(&rf).unwrap_or_default()) {
            if k.len() != 3 || k[0] != b"workers" || ![&b"pid"[..], b"replPid", b"sessionId", b"cwd"].contains(&k[2].as_slice()) {
                continue;
            }
            let v = v.strip_prefix(b"\"").unwrap_or(&v);
            let v = v.strip_suffix(b"\"").unwrap_or(v).to_vec();
            let i = match w.iter().position(|x| x.0 == k[1]) {
                Some(i) => i,
                None => {
                    w.push((k[1].clone(), Vec::new()));
                    w.len() - 1
                }
            };
            let e = &mut w[i].1;
            e.retain(|x| x.0 != k[2]);
            e.push((k[2].clone(), v));
        }
        let get = |e: &[(B, B)], k: &[u8]| e.iter().find(|x| x.0 == k).map_or(B::new(), |x| x.1.clone());
        if let Some((_, e)) = w.iter().find(|(_, e)| get(e, b"pid") == pid || get(e, b"replPid") == pid) {
            sid = get(e, b"sessionId");
            cwd = unjs(&get(e, b"cwd"));
        }
    }
    if cwd.is_empty() {
        cwd = dir.to_vec();
    }
    if sid.is_empty() && !cwd.is_empty() {
        let d = p(&crate::ctx_detail::join(&crate::ctx_detail::join(&cd, b"projects"), &claude_mangle(&cwd)));
        if let (Some(st), true) = (crate::ctx_detail::proc_started(pid), d.is_dir()) {
            let now = std::time::SystemTime::now();
            let secs = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).map_or(0.0, |x| x.as_secs_f64());
            let mins = ((secs(now) - st) / 60.0).floor() + 2.0;
            if let Some(t) = newest_jsonl(&d, |m| ((secs(now) - secs(m)) / 60.0).ceil() < mins) {
                sid = t.file_stem().map(|x| x.as_encoded_bytes().to_vec()).unwrap_or_default();
                tp = pb(&t);
            }
        }
    }
    sid_ok(&sid).then_some((sid, cwd, tp))
}
/// the newest *.jsonl right in D whose time OK takes
pub(crate) fn newest_jsonl(d: &Path, ok: impl Fn(std::time::SystemTime) -> bool) -> Option<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = crate::nf::read_dir(d)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().as_encoded_bytes().ends_with(b".jsonl") && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|x| ok(x.0))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    v.into_iter().next().map(|x| x.1)
}
/// kit.ps1's Claude-Where: (id, folder, transcript) (transcript: only one under ~/.claude/projects that is there, else
/// empty), none when there is no session
pub(crate) fn claude_where(pid: &[u8], dir: &[u8]) -> Option<(B, B, B)> {
    let (sid, mut cwd, mut tp) = claude_session(pid, dir)?;
    if cwd.is_empty() {
        cwd = dir.to_vec();
    }
    let pd = crate::ctx_detail::join(&crate::ctx_detail::claude_home(), b"projects");
    if !crate::ctx_detail::under(&tp, &pd) || !tp.ends_with(b".jsonl") || !p(&tp).is_file() {
        tp.clear();
    }
    if tp.is_empty() {
        tp = crate::ctx_detail::join(&crate::ctx_detail::join(&pd, &claude_mangle(&cwd)), &cat(&[&sid, b".jsonl"]));
    }
    if !p(&tp).is_file() {
        tp.clear();
    }
    Some((sid, cwd, tp))
}
/// That Claude's transcript (kit.ps1's Claude-Ctx): its own session's (claude_where), else the newest of its folder
/// (projects/<DIR mangled>); none: neither
pub(crate) fn claude_transcript_of(pid: &[u8], dir: &[u8]) -> Option<PathBuf> {
    if !pid.is_empty() {
        if let Some((_, _, t)) = claude_where(pid, dir).filter(|w| !w.2.is_empty()) {
            return Some(p(&t));
        }
    }
    if dir.is_empty() {
        return None;
    }
    let d = p(&crate::ctx_detail::join(&crate::ctx_detail::join(&crate::ctx_detail::claude_home(), b"projects"), &claude_mangle(dir)));
    newest_jsonl(&d, |_| true)
}
/// claude_ctx from a transcript: its last reply's usage (or what is left after its last compaction)
pub(crate) fn claude_from_transcript(t: &Path) -> B {
    let lim = claude_limit(&pb(t));
    let (b, cut) = ctx_read_lines(t, |b, cut| claude_last_of(b, cut).0 == b"more");
    let (which, line, cb) = claude_last_of(&b, cut);
    let m = str_of(b"model", &line);
    let mut w = setting_window(&m);
    if w.is_empty() {
        let mm = m.as_slice();
        let big = mm.ends_with(b"[1m]") || [&b"opus-5"[..], b"opus-4-7", b"opus-4-8", b"sonnet-5", b"fable", b"mythos", b"haiku-5"].iter().any(|k| index_of(mm, k).is_some());
        w = if big { b"1000000".to_vec() } else if mm.starts_with(b"claude-") || mm.starts_with(b"anthropic/") { b"200000".to_vec() } else { B::new() };
    }
    if which == b"cut" {
        return ctx_json(b"claude", &num_of(b"postTokens", &cb), &w, b"transcript", &m, lim);
    }
    if line.is_empty() {
        return ctx_json(b"claude", b"", b"", b"transcript", b"", lim);
    }
    let j = after_key(b"usage", &line);
    let u = n(&num_of(b"input_tokens", &j)) + n(&num_of(b"cache_creation_input_tokens", &j)) + n(&num_of(b"cache_read_input_tokens", &j));
    ctx_json(b"claude", (u as i64).to_string().as_bytes(), &w, b"transcript", &m, lim)
}
/// claude_ctx from what the status line kept (ctx/claude-<pid>.json): its numbers, or what is left after a compaction since
pub(crate) fn claude_status(j: &[u8]) -> B {
    let u = num_of(b"used", j);
    let m = str_of(b"model", j);
    let mut w = setting_window(&m);
    if w.is_empty() {
        w = num_of(b"window", j);
    }
    let t = str_of(b"transcript", j);
    let tf = p(&t);
    let (which, _, cb) = if tf.is_file() { let (b, cut) = tail_lines(&tf, 1048576); claude_last_of(&b, cut) } else { (B::new(), B::new(), B::new()) };
    if which == b"cut" {
        ctx_json(b"claude", &num_of(b"postTokens", &cb), &w, b"compacted", &m, claude_limit(&t))
    } else {
        ctx_json(b"claude", &u, &w, b"statusline", &m, claude_limit(&t))
    }
}

fn context_use() -> i32 {
    put(true, "kit: 用法：kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--detail [--fresh]]\n".as_bytes());
    1
}
/// an agent run as another user (sudo -i): its conversation is in that user's home, not readable here; the folder's newest would
/// be another agent's (no numbers rather than someone else's). That user may keep its agents' kit context --detail where this
/// one can read it (KIT_ROOT_VIEW/context-<its agent's pid>.json, from its cron): that, with user and age (s); else user, why
#[cfg(unix)]
fn other_context(pid: &[u8], tool: &[u8], user: &[u8]) -> B {
    let view = env("KIT_ROOT_VIEW");
    let d = if view.is_empty() { PathBuf::from("/var/lib/kit-root-view") } else { p(&view) };
    let kept = other_agent(pid, user).and_then(|q| {
        let f = d.join(format!("context-{}.json", s(&q)));
        let age = Sh::new(Kit::from_env().conf).now() - std::fs::metadata(&f).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        let mut j = crate::nf::read(&f).ok().filter(|_| age <= 300)?;
        j.truncate(1048576);
        let j = chomp(j);
        (j.starts_with(b"{") && j.len() > 1 && j.ends_with(b"}")).then(|| cat(&[&j[..j.len() - 1], b", \"user\": ", &json_s(user), b", \"age\": ", age.to_string().as_bytes(), b"}\n"]))
    });
    kept.unwrap_or_else(|| {
        let why = cat(&["這個 agent 用 ".as_bytes(), user, " 帳號跑，這個帳號讀不到它的對話（在它自己那格用 ".as_bytes(), user, " 跑 kit context 才看得到）".as_bytes()]);
        cat(&[b"{\"tool\": ", &json_s(tool), b", \"used\": null, \"window\": null, \"pct\": null, \"source\": \"\", \"model\": \"\", \"user\": ", &json_s(user), b", \"why\": ", &json_s(&why), b"}\n"])
    })
}
/// kit context --pid PID [--tool T] [--dir D] [--detail [--fresh]]
pub fn context_main(args: &[B]) -> i32 {
    crate::sh::json_out(true); // (Windows: its JSON ends in LF, as kit.ps1's)
    let (mut pid, mut tool, mut dir, mut detail, mut fresh) = (B::new(), B::new(), B::new(), false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_slice() {
            b"--pid" | b"--tool" | b"--dir" if i + 1 < args.len() => {
                let v = args[i + 1].clone();
                match args[i].as_slice() {
                    b"--pid" => pid = v,
                    b"--tool" => tool = v,
                    _ => dir = v,
                }
                i += 2;
                continue;
            }
            b"--detail" => detail = true,
            b"--fresh" => fresh = true,
            _ => return context_use(),
        }
        i += 1;
    }
    if !digits(&pid) {
        return context_use();
    }
    if tool.is_empty() {
        tool = guess_tool(&pid);
    }
    let tool = crate::llm::canon(tool);
    #[cfg(unix)] // (Windows: kit.ps1's Other-User says none there)
    if pid != b"1" {
        // (not pid 1: everything is under it)
        let u = other_user(&pid);
        if !u.is_empty() {
            put(false, &other_context(&pid, &tool, &u));
            return 0;
        }
    }
    let dir = || if dir.is_empty() { proc_cwd(&pid) } else { dir.clone() };
    let ctx = Kit::from_env().conf.join("ctx");
    // the kept numbers (and details) of processes that are gone
    let mut fs: Vec<PathBuf> = crate::nf::read_dir(&ctx).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    fs.sort();
    for x in fs {
        let nm = x.file_name().map(|v| v.as_encoded_bytes().to_vec()).unwrap_or_default();
        let Some(r) = nm.strip_prefix(b"claude-").or_else(|| nm.strip_prefix(b"detail-")) else { continue };
        let Some(q) = r.strip_suffix(b".json") else { continue };
        if !x.is_file() || !digits(q) || q == pid.as_slice() || alive(q) {
            continue;
        }
        let _ = crate::nf::remove_file(&x);
    }
    let pk = if crate::llm::does(&tool, Llm::parks_jobs) { claude_parked(&pid) } else { pid.clone() };
    if detail {
        return crate::ctx_detail::detail(&pk, &tool, &dir(), fresh);
    }
    let out = match Llm::of(&tool) {
        Some(Llm::Claude) => crate::ctx_detail::claude_ctx(&pk, &dir()),
        Some(Llm::Codex) => codex_ctx(&dir(), &pk),
        Some(Llm::Omp) => {
            let now = Sh::new(Kit::from_env().conf).now();
            match crate::open::omp_session(&p(&omp_dir()), &pk, &dir(), now) {
                Some(f) if f.is_file() => omp_ctx_json(&f),
                _ => ctx_json(b"omp", b"", b"", b"", b"", None),
            }
        }
        None => ctx_json(b"", b"", b"", b"", b"", None),
    };
    put(false, &out);
    0
}

// ---------- kit codex-guard: Codex's PreToolUse hook (each shell command, each patch) ----------

fn gtrim(s: &[u8]) -> &[u8] {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n');
    let a = s.iter().take_while(|c| ws(c)).count();
    let e = s.len() - s[a..].iter().rev().take_while(|c| ws(c)).count();
    &s[a..e]
}
/// cmd ~ /(^|\n)\*\*\* K File:/
fn patch_has(cmd: &[u8], ks: &[&[u8]]) -> bool {
    ks.iter().any(|k| {
        let t = cat(&[b"*** ", k, b" File:"]);
        cmd.starts_with(&t) || index_of(cmd, &cat(&[b"\n", &t])).is_some()
    })
}
/// CODEX_GUARD_AWK : why Codex may not (empty: it may)
fn codex_guard_says(tool: &[u8], cmd: &[u8], only: &[u8], deny: &[u8]) -> B {
    let only: Vec<&[u8]> = only.split(|&c| c == b',' || c == b'\n').map(gtrim).filter(|o| !o.is_empty()).collect();
    let lim = !only.is_empty();
    let has = |x: &[u8]| only.contains(&x);
    let d: Vec<&[u8]> = if deny.is_empty() { Vec::new() } else { deny.split(|&c| c == b'\n').collect() };
    let not_allowed = |d: &[u8]| cat(&[b"kit: ", d, b" is not allowed (tools.deny)"]);
    if tool == b"apply_patch" {
        let add = patch_has(cmd, &[b"Add"]);
        let chg = patch_has(cmd, &[b"Update", b"Delete"]);
        if lim && add && !has(b"Write") {
            return b"kit: this agent does not use Write (tools.only): no new files".to_vec();
        }
        if lim && chg && !has(b"Edit") && !has(b"MultiEdit") {
            return b"kit: this agent does not use Edit (tools.only): no changing files".to_vec();
        }
        for x in &d {
            let x = gtrim(x);
            let t = x.strip_suffix(b"(*)").or_else(|| x.strip_suffix(b"()")).unwrap_or(x);
            if (add && t == b"Write") || (chg && (t == b"Edit" || t == b"MultiEdit")) {
                return not_allowed(x);
            }
        }
        return B::new();
    }
    if tool != b"Bash" {
        return B::new();
    }
    if lim && !has(b"Bash") {
        return b"kit: this agent does not use Bash (tools.only)".to_vec();
    }
    // the pieces: split at && || ; | & new lines ( ) `
    let mut pieces: Vec<B> = vec![B::new()];
    let mut i = 0;
    while i < cmd.len() {
        let two = &cmd[i..(i + 2).min(cmd.len())];
        if two == b"&&" || two == b"||" {
            pieces.push(B::new());
            i += 2;
        } else if b";|&\n()`".contains(&cmd[i]) {
            pieces.push(B::new());
            i += 1;
        } else {
            pieces.last_mut().unwrap().push(cmd[i]);
            i += 1;
        }
    }
    if cmd.is_empty() {
        pieces.clear();
    }
    for x in &d {
        let x = gtrim(x);
        if matches!(x, b"Bash" | b"Bash()" | b"Bash(*)") {
            return not_allowed(x);
        }
        if !(x.len() > 6 && x.starts_with(b"Bash(") && x.ends_with(b")")) {
            continue;
        }
        let mut spec = &x[5..x.len() - 1];
        let pre = spec.ends_with(b":*");
        if pre {
            spec = &spec[..spec.len() - 2];
        }
        if pieces.iter().any(|p| {
            let p = gtrim(p);
            if pre {
                !spec.is_empty() && p.starts_with(spec)
            } else {
                p == spec
            }
        }) {
            return not_allowed(x);
        }
    }
    B::new()
}

/// FILE's bytes: Ok(None) not there, Err: there (or not known) but not read
pub(crate) fn there(f: &Path) -> Result<Option<B>, ()> {
    match std::fs::metadata(f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
        Ok(m) if m.is_dir() => Err(()),
        Ok(_) => crate::nf::read(f).map(Some).map_err(|_| ()),
    }
}
/// kit codex-guard : what Codex hands over on stdin; tools.only and tools.deny, then sendcheck (hc send names the card)
pub fn codex_guard_main() -> i32 {
    crate::sh::json_out(true); // (Windows: its JSON ends in LF, as kit.ps1's)
    let inp = chomp(stdin_all());
    // What Codex sent and kit cannot read (on purpose not as bash and kit.ps1, which let it through): JSON broken or empty, no
    // tool_name, a shell command or patch whose tool_input.command is missing, not a string or empty. Said no to, unless
    // this machine surely has no tools.only and no tools.deny (then nothing to hold back: let through, so a Codex that changes
    // its format does not stop everyone without limits); rules that cannot be read say no as always (cannot, below)
    // (a JSON object at the top: [] or a bare string or number is not what Codex sends)
    let ok_json = inp.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'{') && crate::json::Doc::parse(&inp).is_ok();
    // (tool_name at the top and a string: one in tool_input, a number, null: none)
    let tn = if ok_json { crate::hook::json_at(&inp, &[b"tool_name"]) } else { B::new() };
    let tool = if tn.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'"') { crate::hook::json_unq(&tn) } else { B::new() };
    let raw = crate::hook::json_at(&inp, &[b"tool_input", b"command"]);
    let unread: Option<&str> = if inp.iter().all(|c| c.is_ascii_whitespace()) {
        Some("空的") // (json.rs takes nothing for a document)
    } else if !ok_json {
        Some("不是 JSON 物件")
    } else if tool.is_empty() {
        Some("沒有 tool_name")
    } else if tool != b"Bash" && tool != b"apply_patch" {
        return 0;
    } else if raw.is_empty() {
        Some("沒有 tool_input.command")
    } else if raw.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'"') {
        Some("tool_input.command 不是字串")
    } else if crate::hook::json_unq(&raw).is_empty() {
        Some("tool_input.command 是空的")
    } else {
        None
    };
    let kit = Kit::from_env();
    let rd = kit.conf.join("ctx/required-deny.txt");
    // (the team's rules there but not read: a file it cannot open or read (locked, no permission), a yaml with an error, a
    // source line it cannot use: not let through, as if one said no; kit.ps1 let it through)
    let cannot = || {
        put(false, &crate::hook::deny("kit: the team's tool rules (required.tools.deny: ctx/required-deny.txt, machine.yaml or a source's kit.yaml) cannot be read, so nothing runs until it is fixed: run kit check".as_bytes()));
        0
    };
    let Ok(rdx) = there(&rd) else { return cannot() };
    let my = kit.conf.join("machine.yaml");
    let deny = if let Some(d) = rdx {
        chomp(d)
    } else if !matches!(there(&my), Ok(None)) {
        // required_deny: each source's kit.yaml required.tools.deny, once each (kit sync keeps it in ctx/required-deny.txt):
        // machine.yaml or a kit.yaml there but not read, a yaml error, a source line it cannot use (an empty one: - or - ""): cannot
        if there(&my).is_err() {
            return cannot();
        }
        let mut ck = crate::check::Ck::from_env();
        let mut v: Vec<B> = Vec::new();
        let Ok(dirs) = ck.src_dirs() else { return cannot() };
        for d in &dirs {
            let ky = cat(&[d.as_slice(), b"/kit.yaml"]);
            if there(&p(&ky)).is_err() {
                return cannot();
            }
            for x in ck.yget(&ky, b"required.tools.deny") {
                if x.iter().any(|c| !matches!(c, b' ' | b'\t')) && !v.contains(&x) {
                    v.push(x);
                }
            }
        }
        if !ck.err.is_empty() {
            return cannot();
        }
        chomp(v.join(&b'\n'))
    } else {
        B::new()
    };
    let (o, d) = (env("KIT_CODEX_ONLY"), env("KIT_CODEX_DENY"));
    if let Some(w) = unread {
        if deny.is_empty() && o.is_empty() && d.is_empty() {
            return 0;
        }
        put(false, &crate::hook::deny(format!("kit: codex-guard 讀不懂 Codex 送來的內容（{w}），不讓它執行").as_bytes()));
        return 0;
    }
    let cmd = chomp(crate::hook::json_unq(&raw));
    let mut why = codex_guard_says(&tool, &cmd, b"", &deny);
    if why.is_empty() && !(o.is_empty() && d.is_empty()) {
        why = codex_guard_says(&tool, &cmd, &o, &d);
    }
    let sh = Sh::new(kit.conf.clone());
    // (in kit's sandbox unless both say it is not: what it was started with, and kit's own note. A Codex the person opened himself,
    // no cell of kit's: hc is his, the rest as the team's list ever had it)
    let cell = env("KIT_TAB");
    #[cfg(unix)]
    let open = env(crate::fence::BOXED) == b"0" && crate::left::is_open(&sh, &cell);
    #[cfg(not(unix))]
    let open = false;
    let his = cell.is_empty() && env(crate::fence::BOXED).is_empty();
    if let Some(x) = crate::fence::outside(&cmd).filter(|x| why.is_empty() && tool == b"Bash" && !open && !(his && x.starts_with("hc "))) {
        why = format!("kit: 這格在沙箱裡，不能跑：{x}（要用就寫成卡上的行動，交給管那件事的格；推分支、開 PR 用 kit pr）").into_bytes();
    }
    // (a command: sendcheck asks the same, Claude's too)
    if why.is_empty() && tool == b"apply_patch" {
        why = crate::shut::says(&sh, true, &tool, &inp).unwrap_or_default();
    }
    if why.is_empty() {
        put(false, &crate::hook::sendcheck(&kit, &sh, false, &inp));
        return 0;
    }
    put(false, &crate::hook::deny(&why));
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn typed_by_him() {
        for x in ["沒看到啊", "繼續", "[Image #38]", "/Users/me/files/t1/phone-20261227-1.jpg 捲不上去", "<pasted_content id=\"1\">\n目標\n</pasted_content>", "幫我看 13:30 的"] {
            assert!(typed(x.as_bytes()), "{x}");
        }
        for x in [
            "", "/clear", "/model opus", "<hc from=\"t2\" channel=\"x\">好了</hc>", "13:34 [#herdr #1272] 等的事到了", "[#herdr #1] 好", "[無卡] 好", "[你的回答] 要你同意：可以",
            "（5 分鐘前送的）13:28 [#herdr #1] 等的時間到了", "<task-notification>\n<task-id>1</task-id>", "Another Claude session sent a message:\n13:34 [#x #1] 好", "This session is being continued from a previous conversation",
        ] {
            assert!(!typed(x.as_bytes()), "{x}");
        }
        // as kit's sends to a cell make them (tell_tier), with no cell's name on them
        for x in ["巡邏：行動 #3 停了", "[全體通知 #3] 先停", "辦公室停擺 20 分鐘，恢復了", "審查格 t8 回來了", "題目 x 站長不知道怎麼做", "你停住的時候，kit 把話留著", "[接回] 分頁 t1"] {
            assert!(!typed(&crate::sh::stamped(x.as_bytes())), "{x}");
        }
        for x in ["叫 next 領工作（13:28:01.123 叫醒）", "kit 剛從這格拿掉了 x"] {
            assert!(!typed(x.as_bytes()), "{x}");
        }
    }
    #[test]
    fn small() {
        assert_eq!(no_hhmm("13:44 [#herdr #377] 等的事到了".as_bytes()), "[#herdr #377] 等的事到了".as_bytes());
        assert_eq!(no_hhmm("9:05 [#x] y".as_bytes()), "[#x] y".as_bytes());
        assert_eq!(no_hhmm("幫我看 13:44 的".as_bytes()), "幫我看 13:44 的".as_bytes());
        assert_eq!(no_hhmm(b"2026 plan"), b"2026 plan");
        let j = br#"{"model": {"id": "m1"}, "x": {"model" : "m2", "id":"i2"}, "used_percentage": 12.5, "n": 7}"#;
        assert_eq!(after(j, b"model"), &br#""m2", "id":"i2"}, "used_percentage": 12.5, "n": 7}"#[..]);
        assert_eq!(str_(after(j, b"model"), b"id"), b"i2".to_vec());
        assert_eq!(pct_of(j), b"13".to_vec());
        assert_eq!(num(j, b"n"), b"7".to_vec());
        assert_eq!(str_of(b"a", b"{\"a\" :\n\"x\"}\n{\"a\": \"y\"}"), b"y".to_vec());
        assert_eq!(num_of(b"used", br#"{"used": 12.9, "used": 3}"#), b"12".to_vec());
        assert_eq!(after_key(b"k", br#"{"k": 1, "k": {"t": 2}}"#), br#"{"t": 2}}"#.to_vec());
        assert_eq!(json_unq(br#" "a\"b\n\u0041\u4e2d" "#), b"a\"b\nA\\u4e2d".to_vec());
        assert_eq!(card_tag(b"[#herdr #12] hi"), Some(12));
        assert_eq!(card_tag(b"[#herdr] hi"), None);
        assert_eq!(codex_pct(100000, 200000), 47);
        assert!(win_codex(br"C:\Users\a\.codex\sessions\2026\x.jsonl") && win_codex(b"C:/a/SESSIONS/12/rollout-x.jsonl") && !win_codex(b"C:/a/sessions/rollout-x.jsonl") && !win_codex(b"C:/a/.codex/sessions"));
        assert!(win_path_has(br"C:\h\.omp\agent\sessions\x\y.jsonl", &[b".omp", b"agent", b"sessions"], b".jsonl") && !win_path_has(b"x.omp/agent/sessions/y.jsonl", &[b".omp", b"agent", b"sessions"], b".jsonl"));
        assert_eq!(ctx_unjs(br#"C:\\a\/b\"c"#), br#"C:\a/b"c"#.to_vec());
        assert_eq!(ps_num(b"n", br#"{"n" : 12.5, "n": 3}"#), b"12".to_vec());
        assert_eq!(ps_str(b"m", br#"{"m":"a", "m": "b"}"#), b"a".to_vec());
        assert_eq!(ps_after(b"u", br#"{"u": 1, "u":{"x": 2}}"#), br#"{"x": 2}}"#);
        assert_eq!(codex_guard_says(b"Bash", b"ls && git push origin", b"", b"Bash(git push:*)"), b"kit: Bash(git push:*) is not allowed (tools.deny)".to_vec());
        assert!(codex_guard_says(b"Bash", b"git pushx", b"", b"Bash(git push)").is_empty());
        assert_eq!(codex_guard_says(b"apply_patch", b"*** Begin Patch
*** Add File: a", b"Edit", b""), b"kit: this agent does not use Write (tools.only): no new files".to_vec());
        assert_eq!(codex_guard_says(b"apply_patch", b"x
*** Update File: a", b"", b" Edit(*) "), b"kit: Edit(*) is not allowed (tools.deny)".to_vec());
        let l = leaves(br#"{"modelSettings": {"m": {"autoCompactWindow": "400000"}}, "autoCompactWindow": {"a": 1}}"#);
        assert_eq!(json_get_leaf(&l, b"modelSettings.m.autoCompactWindow"), b"400000".to_vec());
        assert_eq!(json_get_leaf(&l, b"autoCompactWindow"), b"{".to_vec());
    }
    #[cfg(unix)]
    #[test]
    fn whose_agent() {
        let t = |l: &[(&str, &str, &str, &str)]| l.iter().map(|x| UserProc { user: x.0.into(), pid: x.1.into(), ppid: x.2.into(), comm: x.3.into() }).collect::<Vec<_>>();
        let mine = [("me", "10", "1", "/bin/zsh"), ("me", "20", "10", "/Users/me/.local/bin/claude"), ("me", "30", "20", "bash"), ("root", "40", "30", "top")];
        assert_eq!(other_in(t(&mine), b"me", b"20"), b"".to_vec(), "top (root's on macOS) in the background of this user's own agent");
        assert_eq!(other_in(t(&mine), b"me", b"10"), b"".to_vec(), "... asked by the terminal's shell");
        let roots = [("me", "10", "1", "bash"), ("root", "20", "10", "sudo"), ("root", "30", "20", "claude"), ("root", "40", "30", "bash")];
        assert_eq!(other_in(t(&roots), b"me", b"10"), b"root".to_vec(), "sudo -i, then an agent");
        assert_eq!(other_in(t(&roots[..2]), b"me", b"10"), b"root".to_vec(), "sudo -i alone");
    }
}
