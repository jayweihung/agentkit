//! kit uninstall [--self] in Rust (#291): unix/kit's cmd_uninstall, the same words, files and tool calls. Takes out what kit
//! put in Claude, Codex and omp: kit's blocks in CLAUDE.md, AGENTS.md and Codex's config.toml (what Codex added there moved
//! out first), then kit sync's own parts with nothing wanted (sync-blocks with no plan, sync-skills, sync-mcp-json,
//! sync-plugins: kit-rs run again, as bash's rs_sync runs it; kit's MCP plugin for Claude), kit's marketplace, kit's deny
//! rules, hooks, statusLine and compact in ~/.claude/settings.json, omp's compact, Codex's hooks.json and omp's hook module;
//! then state.tsv, machine.yaml and kit's other files (--self: kit itself too). A file it could not change (a begin marker
//! without its end): the rest done, said, exit 1, state.tsv kept. unix/kit hands it over at its top; kit's lock first.
//! The folders with their own (kit add --dir) first: their .agentkit out, then kit sync's part for a folder (sync-dir).
//! What it cannot read or write is looked for before anything is: said, exit 1, nothing taken out (its bash went, #357).
//! Windows (kit.ps1's Cmd-Uninstall): --self takes kit's folder off the user's PATH (the registry's raw value, REG_EXPAND_SZ)
//! and, for an installed copy (lib\.repo), the folder itself once this kit-rs.exe has ended (a running .exe cannot go).
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::{get_tr, Edit};
use crate::items::State;
use crate::llm::Llm;
use crate::sync_blocks::read_tab;
use crate::sync_files::{block_plan, block_write, bp, cat, file_real, is_dir, records, Paths, BEGIN_MARK, END_MARK, TOML_BEGIN, TOML_END, TOP_BEGIN, TOP_END};
use std::io::Write;
use crate::os::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};

const C: &str = "uninstall"; // (Edit's code: not used, any error: left)

fn out(m: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(m).and_then(|_| o.flush());
}
fn say(m: &[u8]) {
    out(&cat(&[m, b"\n"]));
}
fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}

/// a file's lines as bash's while read -r reads them (the last one only with its new line), IFS TAB, 3 fields
fn tsv(f: &[u8]) -> Vec<Vec<B>> {
    let d = crate::nf::read(bp(f)).unwrap_or_default();
    let mut s = &d[..];
    let mut v = Vec::new();
    while let Some(i) = s.iter().position(|&c| c == b'\n') {
        v.push(read_tab(&s[..i], 3));
        s = &s[i + 1..];
    }
    v
}
/// awk's NF > 0: a character other than a blank, a tab
fn nf(l: &[u8]) -> bool {
    l.iter().any(|c| !b" \t".contains(c))
}
/// a file can be made in DIR (mktemp's): tried, and taken away again; a folder not there: not looked at
fn can_make(dir: Option<&Path>) -> bool {
    let Some(d) = dir.filter(|d| d.is_dir()) else { return true };
    let t = d.join(format!(".kit-rs-try{}", std::process::id()));
    let ok = crate::nf::OpenOptions::new().write(true).create_new(true).open(&t).is_ok();
    let _ = crate::nf::remove_file(&t);
    ok
}
/// FILE (a file there) can be read and rewritten as bash does: read, a file made next to it, and next to the one its link
/// points at (written there through the link)
fn rewritable(f: &[u8]) -> bool {
    if !is_file(f) {
        return true;
    }
    let p = bp(f);
    let r = file_real(&p);
    let link = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
    crate::nf::read(&p).is_ok() && can_make(p.parent()) && can_make(r.parent()) && (!link || crate::nf::OpenOptions::new().append(true).open(&r).is_ok())
}

/// the folders kit add --dir registered (dirs_registered: lines with something on them, once each)
fn dirs(conf: &[u8]) -> (B, Vec<B>) {
    let f = cat(&[conf, b"/dirs"]);
    let d = if is_file(&f) { crate::nf::read(bp(&f)).unwrap_or_default() } else { B::new() };
    let mut r: Vec<B> = Vec::new();
    for l in records(&d) {
        if nf(l) && !r.iter().any(|x| x == l) {
            r.push(l.to_vec());
        }
    }
    (d, r)
}

/// settings.json's edit (state.tsv's deny, hook, statusline and compact claude rows) and Codex's hooks.json's (hook.codex)
fn ops(p: &Paths) -> (B, B) {
    let st = cat(&[&p.conf, b"/state.tsv"]);
    let sf = bp(&cat(&[&p.claude_dir, b"/settings.json"]));
    let strip = |x: &[u8]| -> B { x.iter().copied().filter(|c| !b" \t\r\n".contains(c)).collect() };
    let (mut a, mut b) = (B::new(), B::new());
    for r in tsv(&st) {
        let (k, n, v) = (&r[0][..], &r[1][..], &r[2][..]);
        match k {
            b"deny" => a.extend_from_slice(&cat(&[b"rmstr\tpermissions.deny\t", n, b"\n"])),
            b"hook" => a.extend_from_slice(&cat(&[b"rmjson\thooks.", n, b"\t", v, b"\n"])),
            b"statusline" if get_tr(&sf, b"statusLine", b" \t\r\n") == strip(v) => a.extend_from_slice(b"del\tstatusLine\n"),
            b"compact" if n == b"claude" && get_tr(&sf, b"env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE", b"\" \t\r\n") == v => a.extend_from_slice(b"del\tenv.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE\n"),
            b"hook.codex" => b.extend_from_slice(&cat(&[b"rmjson\thooks.", n, b"\t", v, b"\n"])),
            _ => {}
        }
    }
    (a, b)
}
/// OPS on F as json_edit would do them: F there, json.awk takes them, and F can be rewritten
fn edit_ok(f: &[u8], ops: &[u8]) -> bool {
    let d = if is_file(f) { crate::nf::read(bp(f)).ok() } else { Some(b"{}\n".to_vec()) };
    d.is_some_and(|d| Edit::result(&d, ops).is_some()) && rewritable(f)
}

/// what stops it, before anything is taken out: why
fn cannot(p: &Paths, me: bool) -> Result<(), B> {
    let no = |m: &[&[u8]]| Err(cat(m));
    let conf = &p.conf;
    let st = State::from_conf(&bp(conf));
    let (d, regs) = dirs(conf);
    if d.contains(&0) || std::str::from_utf8(&d).is_err() {
        return no(&[conf, "/dirs（有自己東西的資料夾清單）讀不懂".as_bytes()]);
    }
    let sd = crate::nf::read(&st.0).unwrap_or_default(); // (none: not set up; what kit can tell by itself taken out)
    if sd.contains(&0) {
        return no(&[conf, "/state.tsv 裡有 NUL，讀不懂".as_bytes()]);
    }
    if !can_make(Some(&bp(conf))) {
        return no(&["沒辦法寫 ".as_bytes(), conf]);
    }
    let mut rm: Vec<B> = [&b"state.tsv"[..], b"machine.yaml", b"blocked.tsv"].iter().map(|x| cat(&[conf, b"/", x])).collect();
    if me && cfg!(unix) {
        rm.push(cat(&[&p.home, b"/.local/bin/kit"]));
    }
    if let Some(x) = rm.iter().find(|x| std::fs::symlink_metadata(bp(x)).is_ok_and(|m| m.is_dir())) {
        return no(&[x, " 是資料夾，不是 kit 的檔".as_bytes()]);
    }
    for f in [cat(&[&p.claude_dir, b"/CLAUDE.md"]), cat(&[&p.codex_dir, b"/AGENTS.md"]), cat(&[&p.omp_dir, b"/AGENTS.md"]), cat(&[&p.codex_dir, b"/config.toml"])] {
        if !rewritable(&f) {
            return no(&["沒辦法讀或寫 ".as_bytes(), &f]);
        }
    }
    if crate::sync_blocks::blocked_odd(conf) {
        return no(&[conf, "/blocked.tsv 裡有一行 kit 讀不懂，或它指到的設定檔寫壞了".as_bytes()]);
    }
    let plain = crate::sync_plugins::plain;
    let mut ks: Vec<&[u8]> = vec![b"skill", b"skill.agents", b"mcp", b"mcp.omp", b"mcp.claude"];
    if !st.list(b"plugin").is_empty() {
        ks.extend_from_slice(&[b"plugin", b"plugin.claude", b"plugin.codex", b"plugin.omp"]);
    }
    if let Some(n) = ks.iter().flat_map(|k| st.list(k)).find(|n| !plain(n)) {
        return no(&[conf, "/state.tsv 裡有一個名字不對：".as_bytes(), &n]);
    }
    for d in regs.iter().filter(|d| is_dir(d)) {
        if crate::sync_dirs::odd(&mut Ck::from_env(), conf, &st, d).is_err() {
            return no(&["資料夾 ".as_bytes(), d, " 的 .agentkit，或 state.tsv 裡它的那幾行，kit 讀不懂".as_bytes()]);
        }
    }
    let json = |f: &B| cat(&[f, " 不是正確的 JSON，或沒辦法寫".as_bytes()]);
    for (f, k) in [(p.claude_json.clone(), &b"mcp"[..]), (cat(&[&p.omp_dir, b"/mcp.json"]), b"mcp.omp")] {
        let dels: B = st.list(k).iter().flat_map(|n| cat(&[b"del\tmcpServers.", n, b"\n"])).collect();
        if !dels.is_empty() && !edit_ok(&f, &dels) {
            return Err(json(&f));
        }
    }
    let (a, b) = ops(p);
    let sj = cat(&[&p.claude_dir, b"/settings.json"]);
    if !a.is_empty() && !edit_ok(&sj, &a) {
        return Err(json(&sj));
    }
    let hf = cat(&[&p.codex_dir, b"/hooks.json"]);
    if !b.is_empty() && is_file(&hf) && !edit_ok(&hf, &b) {
        return Err(json(&hf));
    }
    if crate::sh::in_path("omp").is_some() {
        let mut ck = Ck::from_env();
        crate::sync_hooks::omp_cur(&mut ck, p);
        if !ck.err.is_empty() {
            return Err(ck.bad());
        }
    }
    Ok(())
}

/// kit-rs uninstall [--self] : its exit code
pub fn main(a: &[B]) -> i32 {
    let p = Paths::from_env();
    let me = a.first().is_some_and(|x| x == b"--self");
    let go = |run_it: bool| match cannot(&p, me) {
        Err(m) => {
            warn(&cat(&[&m, "。什麼都沒拿掉；修好後再打一次  kit uninstall".as_bytes()]));
            1
        }
        Ok(()) if run_it => run(&p, me),
        Ok(()) => 0,
    };
    if go(false) != 0 {
        return 1;
    }
    let lock = match crate::agents::take_lock(&bp(&p.conf)) {
        Ok(l) => l,
        Err(c) => return c,
    };
    // (looked at again with the lock: another kit may have changed them meanwhile)
    let c = go(true);
    if let Some(l) = lock {
        crate::agents::lock_free(&l);
    }
    c
}

/// replace_block FILE BEGIN END with no block (TOP: replace_top_block); false: kit could not (said)
fn block(f: &[u8], b: &[u8], e: &[u8], top: bool) -> bool {
    match block_plan(f, b, e, b"", top) {
        None => true,
        Some(Err(w)) => {
            let _ = std::io::stderr().lock().write_all(&w);
            false
        }
        Some(Ok(n)) => block_write(f, &n).is_ok(),
    }
}
/// kit-rs ARGS as bash's rs_sync runs a part of kit sync (QUIET=1, nothing on stdin): 0, else false
fn part(a: &[&[u8]]) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let mut c = Command::new(me);
    c.args(a.iter().map(|x| std::ffi::OsStr::from_bytes(x))).env("QUIET", "1").env("ONLY", "").env("ALL", "").env("FORCE", "").stdin(Stdio::null());
    if a[0] == b"sync-blocks" {
        c.env("KIT_PLAN", "");
    }
    c.status().is_ok_and(|s| s.code() == Some(0))
}

fn run(p: &Paths, me: bool) -> i32 {
    let conf = &p.conf;
    let st = State::from_conf(&bp(conf));
    let mut left = false;
    // the folders' own: kit's files out of each, .agentkit first; one kit could not finish stays on the list
    let (d, regs) = dirs(conf);
    if !regs.is_empty() {
        let mut kept: Vec<&B> = Vec::new();
        for r in regs.iter().filter(|r| is_dir(r)) {
            if let Some(m) = crate::sync_dirs::links_out(r) {
                warn(&cat(&[&m, "；這個資料夾沒動".as_bytes()]));
                kept.push(r);
                continue;
            }
            let _ = crate::nf::remove_file(bp(&cat(&[r, b"/.agentkit"])));
            if !part(&[b"sync-dir", r]) {
                warn(&cat(&["資料夾 ".as_bytes(), r, " 裡 kit 放的東西沒有全部拿掉".as_bytes()]));
                kept.push(r);
            }
        }
        left |= !kept.is_empty();
        let dl = bp(&cat(&[conf, b"/dirs"]));
        let rest: B = records(&d).iter().filter(|l| !nf(l) || kept.iter().any(|k| k[..] == l[..])).flat_map(|l| cat(&[l, b"\n"])).collect();
        if rest.is_empty() {
            let _ = crate::nf::remove_file(&dl);
        } else {
            // (mktemp's file, mv'd: only you can read it)
            use crate::os::OpenOptionsExt;
            let t = bp(&cat(&[conf, format!("/dirs.rs{}", std::process::id()).as_bytes()]));
            let ok = crate::nf::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&t).and_then(|mut h| h.write_all(&rest)).and_then(|_| crate::nf::rename(&t, &dl));
            if ok.is_err() {
                let _ = crate::nf::remove_file(&t);
            }
        }
    }
    for f in [cat(&[&p.claude_dir, b"/CLAUDE.md"]), cat(&[&p.codex_dir, b"/AGENTS.md"]), cat(&[&p.omp_dir, b"/AGENTS.md"])] {
        left |= !block(&f, BEGIN_MARK, END_MARK, false);
    }
    // codex_block "": what Codex added in kit's block moved out of it first
    let cfg = cat(&[&p.codex_dir, b"/config.toml"]);
    let lastf = cat(&[conf, b"/codex-block.toml"]);
    let last = crate::nf::read(bp(&lastf)).ok().filter(|_| is_file(&lastf));
    if let Some(n) = crate::sync_codex::keep(&cfg, last.as_deref(), b"") {
        if block_write(&cfg, &n).is_ok() && crate::sync_files::env("QUIET").is_empty() {
            say("kit：Codex 自己加在 kit 那段裡的設定（例如信任資料夾）搬到那段外面了，kit 更新時不會再洗掉".as_bytes());
        }
    }
    if block(&cfg, TOML_BEGIN, TOML_END, false) {
        let _ = crate::nf::remove_file(bp(&lastf));
    } else {
        left = true;
    }
    left |= !block(&cfg, TOP_BEGIN, TOP_END, true);
    // kit sync's parts with nothing wanted (quietly)
    let cs = cat(&[&p.claude_dir, b"/skills"]);
    let ags = cat(&[&p.home, b"/.agents/skills"]);
    let om = cat(&[&p.omp_dir, b"/mcp.json"]);
    let parts: [&[&[u8]]; 4] = [&[b"sync-blocks"], &[b"sync-skills", &cs, b"skill"], &[b"sync-skills", &ags, b"skill.agents"], &[b"sync-mcp-json", &p.claude_json, b"mcp"]];
    for a in parts {
        if !part(a) {
            warn(&cat(&["kit 的 ".as_bytes(), a[0], " 沒做完".as_bytes()]));
            left = true;
        }
    }
    {
        // claude_mcp_put mcp ~/.claude.json, nothing wanted: kit's MCP plugin for Claude out
        let mut ck = Ck::from_env();
        let _ = crate::sync_cmcp::put(p, &st, &mut ck, &p.claude_json, &[], None);
    }
    for a in [&[&b"sync-mcp-json"[..], &om, b"mcp.omp"][..], &[b"sync-plugins"]] {
        if !part(a) {
            warn(&cat(&["kit 的 ".as_bytes(), a[0], " 沒做完".as_bytes()]));
            left = true;
        }
    }
    let r = cat(&[conf, b"/plugins"]);
    if is_dir(&r) {
        // kit's marketplace, once nothing of it is installed
        for t in Llm::ALL.map(Llm::name) {
            let Some(tp) = crate::sh::in_path(t) else { continue };
            if crate::sync_blocks::plugin_kits(&st, t.as_bytes()).concat().is_empty() {
                let _ = Command::new(tp).args(["plugin", "marketplace", "remove", "kit"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
        if st.list(b"plugin").concat().is_empty() {
            let rp = bp(&r);
            let _ = if std::fs::symlink_metadata(&rp).is_ok_and(|m| m.is_dir()) { crate::nf::remove_dir_all(&rp) } else { crate::nf::remove_file(&rp) };
        }
    }
    // settings.json: kit's deny rules, hooks, statusLine and compact; omp's compact; Codex's hooks.json
    let (a, b) = ops(p);
    if let Some(ob) = crate::sh::in_path("omp") {
        let mut ck = Ck::from_env();
        let cur = crate::sync_hooks::omp_cur(&mut ck, p);
        crate::sync_hooks::omp_compact(&st, &ob, &cur, b"");
    }
    if !a.is_empty() {
        let ed = Edit { f: bp(&cat(&[&p.claude_dir, b"/settings.json"])), code: C };
        if ed.apply(&a).and_then(|_| crate::claude::prune_deny(&ed)).is_err() {
            left = true;
        }
    }
    let hf = cat(&[&p.codex_dir, b"/hooks.json"]);
    if !b.is_empty() && is_file(&hf) {
        let ed = Edit { f: bp(&hf), code: C };
        left |= ed.apply(&b).is_err();
        for x in [&b"hooks.SessionStart"[..], b"hooks.UserPromptSubmit", b"hooks.PreToolUse", b"hooks.Stop", b"hooks.PostToolUse", b"hooks.SubagentStop", b"hooks"] {
            let v = get_tr(&ed.f, x, b" \n");
            if is_file(&hf) && (v == b"[]" || v == b"{}") && ed.apply(&cat(&[b"del\t", x, b"\n"])).is_err() {
                left = true;
            }
        }
        crate::sync_blocks::drop_made(&st, &hf);
    }
    let oh = cat(&[&p.omp_dir, b"/hooks/pre/kit.js"]);
    if is_file(&oh) && crate::nf::read(bp(&oh)).is_ok_and(|x| x.split(|&c| c == b'\n').next() == Some(crate::sync_hooks::OMP_HOOK_HEAD)) {
        let _ = crate::nf::remove_file(bp(&oh));
    }
    if left {
        warn("有的檔案 kit 沒辦法改（看上面），其他的已經拿掉；修好後再打一次  kit uninstall".as_bytes());
        return 1;
    }
    for x in [&b"state.tsv"[..], b"machine.yaml", b"blocked.tsv"] {
        let _ = crate::nf::remove_file(bp(&cat(&[conf, b"/", x])));
    }
    for x in [&b"deps"[..], b"pydeps", b"mcp-deps", b"placed", b"ctx"] {
        rm_rf(&cat(&[conf, b"/", x]));
    }
    say("kit：已移除 kit 放進 Claude、Codex、omp 的東西（你自己的檔案沒動）".as_bytes());
    let src = crate::sync_files::env("AGENTKIT_SOURCES");
    let src = if src.is_empty() { cat(&[&p.home, b"/agentkit"]) } else { src };
    say(&cat(&["     來源的 clone 還留在 ".as_bytes(), &src]));
    if me {
        #[cfg(unix)]
        {
            let _ = crate::nf::remove_file(bp(&cat(&[&p.home, b"/.local/bin/kit"])));
            rm_rf(&cat(&[&p.home, b"/.local/share/agentkit"]));
        }
        #[cfg(windows)]
        self_win();
        say("kit：kit 本身也移除了".as_bytes());
    }
    0
}
/// (Windows) kit itself: its folder (lib\'s parent) off the user's PATH; an installed copy (lib\.repo) taken away after
/// this kit-rs.exe ends (cmd waits 2 seconds, then rmdir /s /q)
#[cfg(windows)]
fn self_win() {
    let Some(lib) = std::env::current_exe().ok().and_then(|f| f.parent().map(|p| p.to_path_buf())) else { return };
    let dir = if lib.file_name().is_some_and(|n| n.eq_ignore_ascii_case("lib")) { lib.parent().unwrap_or(&lib).to_path_buf() } else { lib.clone() };
    let ds = dir.to_string_lossy().trim_end_matches('\\').to_string();
    if let Some(v) = crate::os::reg_get(crate::os::HKCU, "Environment", "Path", false).filter(|v| !v.is_empty()) {
        let keep: Vec<&str> = v.split(';').filter(|x| !x.is_empty() && !x.trim_end_matches('\\').eq_ignore_ascii_case(&ds)).collect();
        crate::os::reg_set_expand("Environment", "Path", &keep.join(";"));
    }
    if !lib.join(".repo").is_file() {
        return; // (only an installed copy: never a clone kit runs from)
    }
    if ds.contains(['%', '"']) {
        warn(&cat(&["kit 的資料夾名字有 % 或 \"，沒辦法自動刪：請自己刪掉 ".as_bytes(), ds.as_bytes()]));
        return;
    }
    use std::os::windows::process::CommandExt;
    let sys = std::env::var_os("SystemRoot").map_or("C:\\Windows".into(), std::path::PathBuf::from);
    let spawned = Command::new(sys.join(r"System32\cmd.exe"))
        .raw_arg(format!("/d /c \"ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{ds}\"\""))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW (with DETACHED_PROCESS it is ignored, and ping opens a window)
        .spawn();
    if spawned.is_err() {
        warn(&cat(&["沒辦法刪掉 kit 的資料夾：請自己刪掉 ".as_bytes(), ds.as_bytes()]));
    }
}
/// rm -rf PATH (a link: the link)
fn rm_rf(x: &[u8]) {
    let p = bp(x);
    let _ = match std::fs::symlink_metadata(&p) {
        Ok(m) if m.is_dir() => crate::nf::remove_dir_all(&p),
        Ok(_) => crate::nf::remove_file(&p),
        Err(_) => Ok(()),
    };
}
