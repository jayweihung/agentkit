//! kit sync's ~/.claude/settings.json (apply_claude's part after the plugins, unix/kit's claude_settings): the team's tool deny
//! rules, kit's five hooks, its statusLine and the team's compact, written in one json_edit (json.rs) with its backup, the empty
//! ones pruned, state.tsv after. An edit json.awk refuses, a file that keeps changing: as bash's json_edit, its words, then kit stops (5).
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use crate::json::Doc;
use std::path::{Path, PathBuf};

type R<T> = Result<T, &'static str>;
fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
/// json_str (unix/kit's): \ " TAB escaped
pub fn json_str(x: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in x {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// the kit the tools run: ~/.local/bin/kit, else KIT_LIB's
pub(crate) fn kit_path(lib: &Path) -> B {
    let k = cat(&[&env("HOME"), b"/.local/bin/kit"]);
    let ex = std::fs::metadata(bp(&k)).is_ok_and(|m| {
        use crate::os::PermissionsExt;
        m.permissions().mode() & 0o111 != 0
    });
    if ex {
        k
    } else {
        cat(&[lib.as_os_str().as_encoded_bytes(), b"/kit"])
    }
}
/// kit.ps1's Hook-Cmd (Windows): Windows PowerShell running the kit.ps1 next to kit-rs (KIT_RS_PS1), its path with /
pub(crate) fn ps_hook_cmd(a: &[u8]) -> B {
    let ps1: B = env("KIT_RS_PS1").into_iter().map(|c| if c == b'\\' { b'/' } else { c }).collect();
    cat(&[b"powershell -NoProfile -ExecutionPolicy Bypass -File \"", &ps1, b"\" ", a])
}
/// what Claude's settings.json runs for kit ARGS: unix/kit's 'KIT' ARGS; Windows: kit.ps1's Claude-Cmd (the kit.cmd next to
/// lib, its path with / and only of [A-Za-z0-9:/._-]), else its Hook-Cmd
pub(crate) fn claude_cmd(lib: &Path, a: &[u8]) -> B {
    if !cfg!(windows) {
        return cat(&[b"'", &kit_path(lib), b"' ", a]);
    }
    let c: B = crate::sh::pb(&lib.parent().unwrap_or(lib).join("kit.cmd")).into_iter().map(|c| if c == b'\\' { b'/' } else { c }).collect();
    let ok = lib.file_name().is_some_and(|n| n == "lib") && c.iter().all(|&x| x.is_ascii_alphanumeric() || b":/._-".contains(&x)) && bp(&c).is_file();
    if ok { cat(&[&c, b" ", a]) } else { ps_hook_cmd(a) }
}
/// hook_json [ARGS TIMEOUT]
pub(crate) fn hook_json(lib: &Path, args: &[u8], t: &[u8]) -> B {
    let cmd = claude_cmd(lib, args);
    cat(&[b"{\"hooks\":[{\"type\":\"command\",\"command\":", &json_str(&cmd), b",\"timeout\":", t, b"}]}"])
}
/// json_get FILE PATH | tr -d CHARS ; nothing when the file is not there or not JSON to json.awk
pub(crate) fn get_tr(f: &Path, p: &[u8], del: &[u8]) -> B {
    let Ok(d) = std::fs::read(f) else { return B::new() };
    let Ok(doc) = Doc::parse(&d) else { return B::new() };
    doc.get(p, b"").unwrap_or_default().into_iter().filter(|c| !del.contains(c)).collect()
}

/// json_edit FILE OPS : in memory (the file read again before it is written: changed meanwhile, tried again as bash does)
pub(crate) struct Edit {
    pub f: PathBuf,
    /// kit-rs's exit-3 code when it cannot read or write the file; STOP: kit stops there, said (bash's json_edit dies)
    pub code: &'static str,
}
/// Edit's code for kit sync's parts: a file it cannot read or write stops kit as bash's json_edit's die does (its words kit-rs's)
pub(crate) const STOP: &str = "stop";
impl Edit {
    fn fail(&self, e: std::io::Error) -> R<()> {
        if self.code != STOP {
            return Err(self.code);
        }
        crate::sync_files::stop(&cat(&["沒辦法寫 ".as_bytes(), self.f.as_os_str().as_encoded_bytes(), format!("（{e}）：檔案沒有被改動").as_bytes()]))
    }
    /// the new bytes, or None: json.awk would refuse (bash dies there)
    pub fn result(d: &[u8], ops: &[u8]) -> Option<B> {
        Self::result_sep(d, ops, b"")
    }
    /// json_edit FILE OPS SEP's: SEP joins the keys of a path
    pub fn result_sep(d: &[u8], ops: &[u8], sep: &[u8]) -> Option<B> {
        let mut doc = Doc::parse(d).ok()?;
        doc.apply_ops(ops, sep).ok()?;
        let out = doc.to_bytes();
        Doc::parse(&out).ok()?;
        Some(out)
    }
    /// json_edit's stop when json.awk refuses the edit of D (its own words: json.awk run on it as bash runs it), then bash's die
    pub fn refuse(&self, d: &[u8], ops: &[u8], sep: &[u8]) -> ! {
        use std::process::{Command, Stdio};
        // a folder of its own (0700, a new name, never one already there: the snapshot may hold tokens), as bash's mktemp;
        // none made: json.awk not run, only the die
        let lib = Ck::from_env().lib;
        #[cfg(unix)]
        let t = lib.as_ref().and_then(|_| crate::collect::mktemp_d("kit-rs-refuse")).map(|x| bp(&x));
        #[cfg(not(unix))]
        let t: Option<PathBuf> = None; // (no json.awk on Windows)
        if let (Some(lib), Some(t)) = (lib, t) {
            if std::fs::write(t.join("snap"), d).is_ok() && std::fs::write(t.join("ops"), ops).is_ok() {
                let awk = |a: &[&std::ffi::OsStr], out: &Path| {
                    std::fs::File::create(out).ok().is_some_and(|o| {
                        Command::new("awk").env("LC_ALL", "C").arg("-f").arg(lib.join("json.awk")).args(a).stdin(Stdio::null()).stdout(o).status().is_ok_and(|s| s.success())
                    })
                };
                let (v1, v2) = (cat(&[b"ops=", &crate::sh::pb(&t.join("ops"))]), cat(&[b"sep=", sep]));
                if awk(&["-v".as_ref(), bp(&v1).as_os_str(), "-v".as_ref(), bp(&v2).as_os_str(), t.join("snap").as_os_str()], &t.join("tmp")) {
                    awk(&[t.join("tmp").as_os_str()], &t.join("null"));
                }
            }
            let _ = std::fs::remove_dir_all(&t);
        }
        crate::sync_files::stop(&cat(&["沒辦法更新 ".as_bytes(), self.f.as_os_str().as_encoded_bytes(), "（檔案沒有被改動）".as_bytes()]))
    }
    /// write it as json_edit does: {} first when there is none, the backup of the file as it was, tmp + rename (or through a link)
    pub fn apply(&self, ops: &[u8]) -> R<()> {
        self.apply_sep(ops, b"")
    }
    pub fn apply_sep(&self, ops: &[u8], sep: &[u8]) -> R<()> {
        let mut new = false;
        if !self.f.is_file() {
            if let Some(p) = self.f.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            if let Err(e) = std::fs::write(&self.f, b"{}\n") {
                return self.fail(e);
            }
            new = true;
        }
        for _ in 0..5 {
            let (snap, meta) = match std::fs::read(&self.f).and_then(|d| Ok((d, std::fs::metadata(&self.f)?))) {
                Ok(x) => x,
                Err(e) => return self.fail(e),
            };
            let Some(out) = Self::result_sep(&snap, ops, sep) else { self.refuse(&snap, ops, sep) };
            if std::fs::read(&self.f).ok().as_deref() == Some(&snap[..]) {
                let bk = PathBuf::from(format!("{}.kit-backup", self.f.display()));
                if !new && std::fs::symlink_metadata(&bk).is_err() {
                    if std::fs::write(&bk, &snap).is_ok() {
                        let _ = std::fs::set_permissions(&bk, meta.permissions());
                        if let (Ok(t), Ok(fh)) = (meta.modified(), std::fs::File::options().write(true).open(&bk)) {
                            let _ = fh.set_modified(t);
                        }
                    }
                }
                // a link (dotfiles): renamed onto the file it points at, never written over in place (a crash half way: not JSON,
                // Claude reads none of it, the team's deny rules gone with it)
                return crate::sync_files::put_whole(&self.f, &out).or_else(|e| self.fail(e));
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        crate::sync_files::stop(&cat(&["沒辦法更新 ".as_bytes(), self.f.as_os_str().as_encoded_bytes(), "：別的程式一直在寫它（檔案沒有被改動）".as_bytes()]))
    }
}

/// prune_deny : each of these in settings.json (ED's file) whose value is [] or {}, deleted (a json_edit each)
pub(crate) fn prune_deny(ed: &Edit) -> R<()> {
    for p in [&b"permissions.deny"[..], b"permissions", b"hooks.SessionStart", b"hooks.UserPromptSubmit", b"hooks.Stop", b"hooks.SubagentStop", b"hooks.PreToolUse", b"hooks", b"env"] {
        let v = get_tr(&ed.f, p, b" \n");
        if v == b"[]" || v == b"{}" {
            ed.apply(&cat(&[b"del\t", p, b"\n"]))?;
        }
    }
    Ok(())
}

/// kit-rs claude-settings (env FORCE, KIT_COMPACT: the team's compact bash worked out)
pub fn settings_main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::fallback(c),
    }
}

fn run() -> R<()> {
    use std::io::Write;
    let k = crate::Kit::from_env();
    let mut ck = Ck::from_env();
    let lib = ck.lib.clone().ok_or("check-odd")?;
    let st = State::from_conf(&k.conf);
    let cd = env("CLAUDE_CONFIG_DIR");
    let cdir = if cd.is_empty() { crate::sh::join(&env("HOME"), b".claude") } else { cd };
    let sf = bp(&crate::sh::join(&cdir, b"settings.json"));
    let force = !env("FORCE").is_empty();
    let compact = env("KIT_COMPACT");
    let quiet = !env("QUIET").is_empty();
    let (mut out, mut err) = (B::new(), B::new());
    let say = |o: &mut B, m: &[u8]| {
        if !quiet {
            o.extend_from_slice(m);
            o.push(b'\n');
        }
    };
    // state.tsv changes, in bash's order: (kind, name, Some(value) | None: out)
    let mut sets: Vec<(B, B, Option<B>)> = Vec::new();
    let mut ops = B::new();

    // tool deny rules (one you already have is yours: kit never takes it out)
    let mut req: Vec<B> = Vec::new();
    for d in ck.src_dirs()? {
        req.extend(ck.yget(&cat(&[&d, b"/kit.yaml"]), b"required.tools.deny"));
    }
    let nf = |x: &B| x.iter().any(|&c| !matches!(c, b' ' | b'\t' | b'\n'));
    let mut seen = Vec::new();
    let req: Vec<B> = req.into_iter().filter(|x| nf(x) && !seen.contains(x) && { seen.push(x.clone()); true }).collect();
    let plug = !st.list(b"mcp.claude").is_empty();
    let mut deny: Vec<B> = Vec::new();
    for l in req {
        let mut v = vec![l.clone()];
        if plug && l.starts_with(b"mcp__") {
            v.push(cat(&[b"mcp__plugin_kit-mcp_", &l[5..]]));
        }
        for x in v {
            if nf(&x) && !deny.contains(&x) {
                deny.push(x);
            }
        }
    }
    let have: Vec<B> = match std::fs::read(&sf).ok().and_then(|d| Doc::parse(&d).ok()) {
        Some(doc) => crate::sh::lines(&doc.leaves())
            .filter_map(|l| {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                (f.len() == 4 && f[0] == b"permissions" && f[1] == b"deny" && f[3].first() == Some(&b'"')).then(|| f[3].to_vec())
            })
            .collect(),
        None => Vec::new(),
    };
    let (mut add, mut del) = (Vec::new(), Vec::new());
    for n in &deny {
        if !st.get(b"deny", n).is_empty() || have.contains(&json_str(n)) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"addstr\tpermissions.deny\t", n, b"\n"]));
        add.push(n.clone());
        say(&mut out, &cat(&[b"  deny ", n]));
    }
    // the ones kit put that the sources no longer want (one a line: a rule may have blanks or * in it)
    for n in st.list(b"deny") {
        if n.is_empty() || deny.contains(&n) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"rmstr\tpermissions.deny\t", &n, b"\n"]));
        del.push(n.clone());
        say(&mut out, &cat(&[b"  removed deny ", &n]));
    }
    // kit's hooks, each replaced when its command changes
    let hooks: Vec<(&[u8], B)> = vec![
        (b"SessionStart", hook_json(&lib, b"sync --hook", b"10")),
        (b"UserPromptSubmit", hook_json(&lib, b"handoff-hook", b"5")),
        (b"Stop", hook_json(&lib, b"task stopcheck --hook", b"10")),
        (b"PreToolUse", cat(&[b"{\"matcher\":\"Bash\",", &hook_json(&lib, b"task sendcheck --hook", b"10")[1..]])),
        (b"SubagentStop", hook_json(&lib, b"subagent-hook", b"10")),
    ];
    let mut hook_new = Vec::new();
    for (ev, hj) in &hooks {
        let old = st.get(b"hook", ev);
        if *hj != old {
            if !old.is_empty() {
                ops.extend_from_slice(&cat(&[b"rmjson\thooks.", ev, b"\t", &old, b"\n"]));
            }
            ops.extend_from_slice(&cat(&[b"addjson\thooks.", ev, b"\t", hj, b"\n"]));
            hook_new.push((ev.to_vec(), hj.clone()));
        }
    }
    // the status line (only when there is none of your own; taken out by you: left out, kit sync --force puts it back)
    let sj = cat(&[b"{\"type\":\"command\",\"command\":", &json_str(&claude_cmd(&lib, b"statusline")), b",\"padding\":0}"]);
    let sold = st.get(b"statusline", b"claude");
    let scur = get_tr(&sf, b"statusLine", b" \t\r\n");
    let mut snew = false;
    let strip = |x: &[u8]| -> B { x.iter().copied().filter(|c| !b" \t\r\n".contains(c)).collect() };
    if scur.is_empty() && !sold.is_empty() && !force {
        sets.push((b"statusline".to_vec(), b"claude".to_vec(), None));
        sets.push((b"told".to_vec(), b"statusline-removed".to_vec(), Some(b"1".to_vec())));
        err.extend_from_slice("kit: 你拿掉了 kit 放的 statusLine：kit 不會再加回來，畫面程式看 Claude 的 context 用量改從對話紀錄估（要加回來：kit sync --force）\n".as_bytes());
    } else if scur.is_empty() && !st.get(b"told", b"statusline-removed").is_empty() && !force {
    } else if scur.is_empty() || (!sold.is_empty() && scur == strip(&sold)) {
        if !(!scur.is_empty() && sj == sold) {
            ops.extend_from_slice(&cat(&[b"set\tstatusLine\t", &sj, b"\n"]));
            snew = true;
        }
    } else if st.get(b"told", b"statusline").is_empty() {
        err.extend_from_slice("kit: Claude 已經有自己的 statusLine：kit 不動它，畫面程式看 Claude 的 context 用量改從對話紀錄估（只提醒這一次）\n".as_bytes());
        sets.push((b"told".to_vec(), b"statusline".to_vec(), Some(b"1".to_vec())));
    }
    // the team's compact -> env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE (one kit did not write is yours)
    let cold = st.get(b"compact", b"claude");
    let ccur = get_tr(&sf, b"env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE", b"\" \t\r\n");
    let mut cnew: Option<B> = None;
    if !ccur.is_empty() && ccur != cold {
        if !cold.is_empty() {
            sets.push((b"compact".to_vec(), b"claude".to_vec(), None));
        }
        let told = !st.get(b"told", b"compact-claude").is_empty() || sets.iter().any(|(k, n, _)| k == b"told" && n == b"compact-claude");
        if !compact.is_empty() && ccur != compact && !told {
            err.extend_from_slice(&cat(&["kit: Claude 的 settings.json 已經有自己的 CLAUDE_AUTOCOMPACT_PCT_OVERRIDE（".as_bytes(), &ccur, "）：kit 不動它（團隊設的是 ".as_bytes(), &compact, "）\n".as_bytes()]));
            sets.push((b"told".to_vec(), b"compact-claude".to_vec(), Some(b"1".to_vec())));
        }
    } else if !compact.is_empty() {
        if ccur != compact {
            ops.extend_from_slice(&cat(&[b"set\tenv.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE\t", &json_str(&compact), b"\n"]));
            cnew = Some(compact.clone());
        }
    } else if !ccur.is_empty() {
        ops.extend_from_slice(b"del\tenv.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE\n");
        cnew = Some(b"-".to_vec());
    } else if !cold.is_empty() {
        sets.push((b"compact".to_vec(), b"claude".to_vec(), None));
    }
    // the edit (one json.awk refuses: its words, then bash's die, after all of this is said)
    let ed = Edit { f: sf.clone(), code: STOP };
    // said and written, in bash's order
    {
        let _ = std::io::stderr().lock().write_all(&ck.err);
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&out).and_then(|_| o.flush());
    }
    let mut early = sets.clone();
    // (the statusLine and compact branches change state.tsv before the edit)
    for (k2, n, v) in early.drain(..) {
        match v {
            Some(v) => st.set(&k2, &n, Some(&v)),
            None => st.del(&k2, &n),
        };
    }
    let _ = std::io::stderr().lock().write_all(&err);
    if !ops.is_empty() {
        ed.apply(&ops)?;
        prune_deny(&ed)?;
        match cnew.as_deref() {
            None => {}
            Some(b"-") => {
                st.del(b"compact", b"claude");
            }
            Some(c) => {
                st.set(b"compact", b"claude", Some(c));
            }
        }
        if snew {
            st.set(b"statusline", b"claude", Some(&sj));
            st.del(b"told", b"statusline-removed");
        }
        for n in &add {
            st.set(b"deny", n, Some(b"1"));
        }
        for n in &del {
            st.del(b"deny", n);
        }
        for (ev, hj) in hook_new {
            st.set(b"hook", &ev, Some(&hj));
        }
    }
    Ok(())
}
