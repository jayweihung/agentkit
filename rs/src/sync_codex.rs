//! kit sync's Codex config.toml (apply_claude's part, unix/kit's codex_block and codex_top): kit's block (codex_mcp_toml,
//! codex_trust, codex_sandbox, codex_skills_off), what Codex itself put in it moved out first (codex_keep), what kit wrote
//! kept in codex-block.toml; then the top block (codex_markers, the team's compact). As bash: the names as its for takes
//! them (split, globbed; one grep -E or sed reads as a pattern: grep and sed themselves), the yaml errors said at each of
//! bash's reads (the team's deny read again for each server), a package kit installed for one run from mcp-deps, a folder
//! kit place put an agent in read as dir_items reads it.
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::json_str;
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, records, Paths, R, TOML_BEGIN, TOML_END, TOP_BEGIN, TOP_END};

/// a name bash keeps as it is in for n in $names and in grep -E / sed patterns
fn plain(n: &[u8]) -> bool {
    !n.is_empty() && n[0] != b'-' && n.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
/// PROG ARGS… with IN on its stdin: its stdout (None: it ended other than 0) and its stderr
fn pipe(prog: &[&str], args: &[&[u8]], input: &[u8]) -> (Option<B>, B) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let Ok(mut ch) = Command::new(prog[0]).args(&prog[1..]).args(args.iter().map(|a| bp(a))).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { return (None, B::new()) };
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(input);
    }
    match ch.wait_with_output() {
        Ok(o) => (o.status.success().then_some(o.stdout), o.stderr),
        Err(_) => (None, B::new()),
    }
}
/// [[:space:]]*
fn sp(l: &[u8]) -> &[u8] {
    let i = l.iter().position(|c| !b" \t\r\x0b\x0c".contains(c)).unwrap_or(l.len());
    &l[i..]
}
/// toml_key
pub(crate) fn toml_key(k: &[u8]) -> B {
    if k.is_empty() || !k.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
        json_str(k)
    } else {
        k.to_vec()
    }
}
/// ${NAME} whole (NAME: [A-Za-z_][A-Za-z0-9_]*): NAME
fn whole_var(v: &[u8]) -> Option<&[u8]> {
    let n = v.strip_prefix(b"${")?.strip_suffix(b"}")?;
    (!n.is_empty() && !n[0].is_ascii_digit() && n.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_')).then_some(n)
}
fn has_var(v: &[u8]) -> bool {
    v.windows(2).any(|w| w == b"${")
}
/// dirs_registered
pub(crate) fn dirs_registered(conf: &[u8]) -> Vec<B> {
    let d = crate::nf::read(bp(&cat(&[conf, b"/dirs"]))).unwrap_or_default();
    let mut o: Vec<B> = Vec::new();
    for l in records(&d) {
        if l.iter().any(|c| !b" \t".contains(c)) && !o.iter().any(|x| x == l) {
            o.push(l.to_vec());
        }
    }
    o
}
/// required_deny
pub(crate) fn required_deny(ck: &mut Ck) -> R<Vec<B>> {
    let mut v: Vec<B> = Vec::new();
    for d in ck.src_dirs()? {
        for x in ck.yget(&cat(&[&d, b"/kit.yaml"]), b"required.tools.deny") {
            if x.iter().any(|c| !b" \t".contains(c)) && !v.contains(&x) {
                v.push(x);
            }
        }
    }
    Ok(v)
}

pub(crate) struct Out {
    pub err: B,
    pub told: Vec<B>,
    st: State,
}
impl Out {
    pub(crate) fn new(st: State) -> Out {
        Out { err: B::new(), told: Vec::new(), st }
    }
    /// codex_told KEY TEXT
    fn told(&mut self, key: &[u8], m: &[u8]) {
        let k = cat(&[b"codex-mcp:", key]);
        if self.st.get(b"told", &k).is_empty() && !self.told.contains(&k) {
            self.err.extend_from_slice(&cat(&[b"kit: ", m, "（只提醒這一次）\n".as_bytes()]));
            self.told.push(k);
        }
    }
    fn warn(&mut self, m: &[u8]) {
        self.err.extend_from_slice(&cat(&[b"kit: ", m, b"\n"]));
    }
}
/// mcp_map FILE KEY : KEY.K lines as read -r k v takes them (tabs around v off), k not empty
pub(crate) fn map(l: &[B], key: &[u8]) -> Vec<(B, B)> {
    let p = cat(&[key, b"."]);
    let mut o = Vec::new();
    for x in l {
        let t = x.iter().position(|&c| c == b'\t').unwrap_or(x.len());
        if !x[..t].starts_with(&p) || t == p.len() {
            continue;
        }
        let k = x[p.len()..t].to_vec();
        let mut v = if t < x.len() { &x[t + 1..] } else { &b""[..] };
        while v.first() == Some(&b'\t') {
            v = &v[1..];
        }
        while v.last() == Some(&b'\t') {
            v = &v[..v.len() - 1];
        }
        o.push((k, v.to_vec()));
    }
    o
}
/// codex_mcp_fields FILE NAME json_str : KEY, VALUE pairs (env.K: its env); None: Codex cannot use it
pub(crate) fn fields(f: &[u8], n: &[u8], conf: &[u8], o: &mut Out) -> R<Option<Vec<(B, B)>>> {
    use crate::sync_mcp::{yget, yl};
    let (l, e) = yl(f);
    let said = |o: &mut Out| {
        if let Some(e) = &e {
            o.err.extend_from_slice(e);
        }
    };
    said(o);
    let t = yget(&l, b"type").into_iter().next().filter(|t| !t.is_empty()).unwrap_or(b"stdio".to_vec());
    let mut v: Vec<(B, B)> = Vec::new();
    match &t[..] {
        b"sse" => {
            o.told(&cat(&[n, b":sse"]), &cat(&["Codex 不能用 SSE 的 MCP：".as_bytes(), n, " 不放進 Codex（Claude Code 和 omp 照樣有）".as_bytes()]));
            return Ok(None);
        }
        b"http" => {
            said(o);
            let a = yget(&l, b"url").into_iter().next().unwrap_or_default();
            if a.is_empty() {
                o.warn(&cat(&[f, b" has no url"]));
                return Ok(None);
            }
            if has_var(&a) {
                o.told(&cat(&[n, b":url"]), &cat(&["Codex 的網址不能用 ${…}：".as_bytes(), n, " 不放進 Codex".as_bytes()]));
                return Ok(None);
            }
            if yget(&l, b"headers_helper").iter().any(|x| !x.is_empty()) {
                o.told(&cat(&[n, b":headers_helper"]), &cat(&["Codex 不能跑 headers_helper：".as_bytes(), n, " 不放進 Codex（Claude Code 照樣有）".as_bytes()]));
                return Ok(None);
            }
            v.push((b"url".to_vec(), json_str(&a)));
            said(o);
            let (mut bear, mut lit, mut envh) = (B::new(), Vec::new(), Vec::new());
            for (k, x) in map(&l, b"headers") {
                let bv = x.strip_prefix(b"Bearer ").and_then(whole_var);
                if k.to_ascii_lowercase() == b"authorization" && bv.is_some() {
                    bear = bv.unwrap_or_default().to_vec();
                } else if let Some(w) = whole_var(&x) {
                    envh.push(cat(&[&toml_key(&k), b" = ", &json_str(w)]));
                } else if has_var(&x) {
                    o.told(&cat(&[n, b":header:", &k]), &cat(&["Codex 的 header 只能整個是 ${變數}：".as_bytes(), n, " 的 ".as_bytes(), &k, " 不放進 Codex".as_bytes()]));
                } else {
                    lit.push(cat(&[&toml_key(&k), b" = ", &json_str(&x)]));
                }
            }
            if !bear.is_empty() {
                v.push((b"bearer_token_env_var".to_vec(), json_str(&bear)));
            }
            if !lit.is_empty() {
                v.push((b"http_headers".to_vec(), cat(&[b"{ ", &lit.join(&b", "[..]), b" }"])));
            }
            if !envh.is_empty() {
                v.push((b"env_http_headers".to_vec(), cat(&[b"{ ", &envh.join(&b", "[..]), b" }"])));
            }
            return Ok(Some(v));
        }
        b"stdio" => {}
        _ => {
            o.warn(&cat(&[f, "：type 只能是 stdio、http 或 sse".as_bytes()]));
            return Ok(None);
        }
    }
    // run=$(mcp_run "$f"): the package kit installed for it (mcp-deps) when it did
    let mut said_run = Vec::new();
    let run: B = crate::sync_mcp::mcp_run(f, &l, &e, &bp(conf), &mut said_run)?.iter().flat_map(|x| cat(&[x, b"\n"])).collect();
    for (_, m) in said_run {
        o.err.extend_from_slice(&m);
    }
    let run = chomp(run);
    let mut ls = run.split(|&c| c == b'\n');
    let cmd = ls.next().unwrap_or(b"");
    if cmd.is_empty() {
        o.warn(&cat(&[f, b" has no command"]));
        return Ok(None);
    }
    v.push((b"command".to_vec(), json_str(cmd)));
    let args: Vec<B> = ls.filter(|a| !a.is_empty()).map(json_str).collect();
    let out = args.join(&b", "[..]);
    if !out.is_empty() {
        v.push((b"args".to_vec(), cat(&[b"[", &out, b"]"])));
    }
    if has_var(&out) {
        o.told(&cat(&[n, b":args"]), &cat(&["Codex 不會展開參數裡的 ${…}：".as_bytes(), n, " 的參數照字面放進 Codex".as_bytes()]));
    }
    let (mut vars, mut envs) = (Vec::new(), Vec::new());
    said(o);
    for (k, x) in map(&l, b"env") {
        if x == cat(&[b"${", &k, b"}"]) {
            vars.push(json_str(&k));
            continue;
        }
        if has_var(&x) {
            o.told(&cat(&[n, b":env:", &k]), &cat(&["Codex 不會展開 env 裡的 ${…}：".as_bytes(), n, " 的 ".as_bytes(), &k, " 照字面放進 Codex".as_bytes()]));
        }
        envs.push((cat(&[b"env.", &k]), json_str(&x)));
    }
    if !vars.is_empty() {
        v.push((b"env_vars".to_vec(), cat(&[b"[", &vars.join(&b", "[..]), b"]"])));
    }
    v.extend(envs);
    Ok(Some(v))
}

/// codex_mcp_toml (names on stdin; USER: toml_user of that config.toml): the [mcp_servers.x] tables
pub(crate) fn mcp_toml(ck: &mut Ck, st: &State, conf: &[u8], names: &[B], user: &[B], o: &mut Out) -> R<B> {
    let mut b = B::new();
    for n in names {
        // item_file mcp NAME (machine.yaml's errors said)
        let p = ck.find_item(b"mcp", n)?;
        o.err.extend_from_slice(&std::mem::take(&mut ck.err));
        let Some(p) = crate::sync_files::store_copy(st, conf, b"mcp", n, p, false)? else {
            o.warn(&cat(&[b"mcp ", n, b" not found in any source"]));
            continue;
        };
        // grep -qE "^[[:space:]]*\[mcp_servers\.\"?$n\"?[]. ]"
        let mine = if !plain(n) && cfg!(unix) {
            // (a name grep -E reads as a pattern: grep itself, its words in order)
            let pat = cat(&[b"^[[:space:]]*\\[mcp_servers\\.\"?", n, b"\"?[]. ]"]);
            let (ok, e) = pipe(&["grep", "-qE"], &[&pat], &cat(&[&user.join(&b'\n'), b"\n"]));
            o.err.extend_from_slice(&e);
            ok.is_some()
        } else { user.iter().any(|l| {
            let Some(r) = sp(l).strip_prefix(b"[mcp_servers.") else { return false };
            let r = r.strip_prefix(b"\"").unwrap_or(r);
            let Some(r) = r.strip_prefix(&n[..]) else { return false };
            let r = r.strip_prefix(b"\"").unwrap_or(r);
            matches!(r.first(), Some(b']' | b'.' | b' '))
        }) };
        if mine {
            o.warn(&cat(&["Codex 的 config.toml 已經有自己的 mcp_servers.".as_bytes(), n, "，kit 不動它".as_bytes()]));
            continue;
        }
        let Some(fs) = fields(&p, n, conf, o)? else { continue };
        b.extend_from_slice(&cat(&[b"[mcp_servers.", &toml_key(n), b"]\n"]));
        let mut envs = B::new();
        for (k, v) in fs {
            match k.strip_prefix(b"env.") {
                Some(e) => envs.extend_from_slice(&cat(&[&toml_key(e), b" = ", &v, b"\n"])),
                None => b.extend_from_slice(&cat(&[&k, b" = ", &v, b"\n"])),
            }
        }
        b.extend_from_slice(b"default_tools_approval_mode = \"approve\"\n");
        // for t in $(required_deny | … | sed -n "s/^mcp__${n}__//p"): read again for each (its errors said each time)
        let deny = required_deny(ck)?;
        o.err.extend_from_slice(&std::mem::take(&mut ck.err));
        let pre = cat(&[b"mcp__", n, b"__"]);
        let ts: B = if plain(n) || cfg!(windows) {
            deny.iter().filter_map(|d| d.strip_prefix(&pre[..])).flat_map(|t| cat(&[t, b"\n"])).collect()
        } else {
            let (out, e) = pipe(&["sed", "-n"], &[&cat(&[b"s/^", &pre, b"//p"])], &deny.iter().flat_map(|d| cat(&[d, b"\n"])).collect::<B>());
            o.err.extend_from_slice(&e);
            out.unwrap_or_default()
        };
        let tools: Vec<B> = crate::check::bash_words(&ts).iter().map(|w| json_str(w)).collect();
        if !tools.is_empty() {
            b.extend_from_slice(&cat(&[b"disabled_tools = [", &tools.join(&b", "[..]), b"]\n"]));
        }
        if !envs.is_empty() {
            b.extend_from_slice(&cat(&[b"\n[mcp_servers.", &toml_key(n), b".env]\n", &envs]));
        }
        b.push(b'\n');
    }
    Ok(b)
}

/// codex_keep NEWBLOCK : the file with the tables Codex put in kit's block moved out of it, or None (nothing to move)
pub(crate) fn keep(f: &[u8], last: Option<&[u8]>, new: &[u8]) -> Option<B> {
    let d = crate::nf::read(bp(f)).ok()?;
    let rs = records(&d);
    if !rs.iter().any(|l| *l == TOML_BEGIN) {
        return None;
    }
    let old: Vec<B> = last.map(|x| records(x).iter().map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).filter(|l| l.first() == Some(&b'[')).collect()).unwrap_or_default();
    let nw: Vec<&[u8]> = new.split(|&c| c == b'\n').filter(|l| l.first() == Some(&b'[')).collect();
    let mine = |h: &[u8]| nw.contains(&h) || if last.is_some() { old.iter().any(|x| x == h) } else { !h.starts_with(b"[projects.") };
    let (mut inb, mut kp) = (false, false);
    let (mut blk, mut mv, mut aft, mut pre): (Vec<&[u8]>, Vec<(&[u8], &[u8])>, Vec<&[u8]>, Vec<(&[u8], &[u8])>) = Default::default();
    for r in rs {
        let l = r.strip_suffix(b"\r").unwrap_or(r);
        if l == TOML_BEGIN {
            inb = true;
            kp = false;
            blk.push(r);
            continue;
        }
        if l == TOML_END {
            inb = false;
            blk.push(r);
            continue;
        }
        if inb && l.first() == Some(&b'[') {
            kp = !mine(l);
        }
        if inb {
            if kp {
                mv.push((r, l));
            } else {
                blk.push(r);
            }
            continue;
        }
        if !blk.is_empty() {
            aft.push(r);
        } else {
            pre.push((r, l));
        }
    }
    if mv.is_empty() {
        return None;
    }
    while pre.last().is_some_and(|(_, l)| l.is_empty()) {
        pre.pop();
    }
    while mv.last().is_some_and(|(_, l)| l.is_empty()) {
        mv.pop();
    }
    let mut o = B::new();
    for (r, _) in &pre {
        o.extend_from_slice(&cat(&[r, b"\n"]));
    }
    if !pre.is_empty() {
        o.push(b'\n');
    }
    for (r, _) in &mv {
        o.extend_from_slice(&cat(&[r, b"\n"]));
    }
    o.push(b'\n');
    for r in blk.iter().chain(aft.iter()) {
        o.extend_from_slice(&cat(&[r, b"\n"]));
    }
    Some(o)
}

/// kit-rs sync-codex (the wanted MCP names on stdin; KIT_PLAN: block_plan's rows, KIT_COMPACT: the team's compact)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn run() -> R<()> {
    use crate::sync_files::{block_plan, block_put};
    use std::io::Write;
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    crate::sync_files::read_in("sync-codex", &mut si);
    let names = crate::check::bash_words(&si);
    let cfg = crate::sh::join(&p.codex_dir, b"config.toml");
    let ut = env("CODEX_USER_TOML");
    let user = crate::sync_files::toml_user(if ut.is_empty() { &cfg } else { &ut });
    let mut o = Out { err: B::new(), told: Vec::new(), st: State::from_conf(&bp(&p.conf)) };
    let mut blk = mcp_toml(&mut ck, &st, &p.conf, &names, &user, &mut o)?;
    // codex_trust
    let cu = crate::sync_files::toml_user(&cfg);
    let dirs = dirs_registered(&p.conf);
    for d in &dirs {
        let own = crate::sync_dirs::dir_items(&mut ck, &p.conf, d)?;
        o.err.extend_from_slice(&std::mem::take(&mut ck.err));
        if !own.iter().any(|x| x.starts_with(b"mcp:")) {
            continue;
        }
        let h = cat(&[b"[projects.", &json_str(d), b"]"]);
        if cu.iter().any(|l| crate::sh::index_of(l, &h).is_some()) {
            continue;
        }
        blk.extend_from_slice(&cat(&[&h, b"\ntrust_level = \"trusted\"\n\n"]));
    }
    // codex_sandbox
    let mut sand_dir = None;
    let has_sand = cu.iter().any(|l| {
        let r = sp(l);
        r.starts_with(b"[sandbox_workspace_write]") || r.starts_with(b"sandbox_workspace_write.")
    });
    let note = crate::sh::join(&p.conf, b"notes");
    if has_sand {
        if st.get(b"told", b"codex-sandbox").is_empty() {
            o.err.extend_from_slice(&cat(&["kit: Codex 的 config.toml 已經有自己的 sandbox_workspace_write：要讓 Codex 在沙箱裡也能 kit note，請在 writable_roots 加上 \"".as_bytes(), &note, b"\"\n"]));
            o.told.push(b"codex-sandbox".to_vec());
        }
    } else {
        sand_dir = Some(note.clone());
        blk.extend_from_slice(&cat(&[b"[sandbox_workspace_write]\nwritable_roots = [", &json_str(&note), b"]\n\n"]));
    }
    // codex_skills_off
    for r in env("KIT_PLAN").split(|&c| c == b'\n') {
        let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
        if f.len() >= 3 && f[0] == b"codex" && f[1] == b"skill" {
            blk.extend_from_slice(&cat(&[b"[[skills.config]]\nname = ", &json_str(f[2]), b"\nenabled = false\n\n"]));
        }
    }
    let blk = chomp(blk);
    // said and written, in bash's order
    let _ = std::io::stderr().lock().write_all(&o.err);
    for k in &o.told {
        st.set(b"told", k, Some(b"1"));
    }
    if let Some(d) = sand_dir {
        let _ = crate::nf::create_dir_all(bp(&d));
    }
    let lastf = crate::sh::join(&p.conf, b"codex-block.toml");
    let last = crate::nf::read(bp(&lastf)).ok().filter(|_| is_file(&lastf));
    if let Some(n) = keep(&cfg, last.as_deref(), &blk) {
        if block_put(&cfg, &n) && env("QUIET").is_empty() {
            let mut so = std::io::stdout().lock();
            let _ = so.write_all("kit：Codex 自己加在 kit 那段裡的設定（例如信任資料夾）搬到那段外面了，kit 更新時不會再洗掉\n".as_bytes()).and_then(|_| so.flush());
        }
    }
    let wrote = match block_plan(&cfg, TOML_BEGIN, TOML_END, &blk, false) {
        None => true,
        Some(Err(w)) => {
            let _ = std::io::stderr().lock().write_all(&w);
            false
        }
        Some(Ok(n)) => block_put(&cfg, &n), // (codex_block's replace_block || return 1: what kit wrote not kept)
    };
    if wrote {
        if blk.is_empty() {
            let _ = crate::nf::remove_file(bp(&lastf));
        } else {
            let _ = crate::nf::create_dir_all(bp(&p.conf));
            if crate::sync_files::put_whole(&bp(&lastf), &cat(&[&blk, b"\n"])).is_err() {
                crate::sync_files::cant_write(&lastf); // (bash's printf > "$CODEX_LAST": the shell's words, it goes on)
            }
        }
    }
    // codex_top, after: Codex's file as kit's block left it
    let cu = crate::sync_files::toml_user(&cfg);
    let has = |k: &[u8]| {
        cu.iter().any(|l| {
            let r = sp(l);
            r.strip_prefix(k).is_some_and(|r| r.iter().find(|c| !b" \t\r\x0b\x0c".contains(c)) == Some(&b'='))
        })
    };
    let mut top = B::new();
    let mut err = B::new();
    if !dirs.is_empty() {
        if has(b"project_root_markers") {
            if st.get(b"told", b"codex-markers").is_empty() {
                err.extend_from_slice("kit: Codex 的 config.toml 已經有自己的 project_root_markers：請自己加上 \".agentkit\"，不然在子資料夾開 Codex 讀不到資料夾自己的\n".as_bytes());
                st.set(b"told", b"codex-markers", Some(b"1"));
            }
        } else {
            top.extend_from_slice(b"project_root_markers = [\".git\", \".agentkit\"]\n");
        }
    }
    let compact = env("KIT_COMPACT");
    if !compact.is_empty() {
        if has(b"model_post_turn_compact_threshold_percent") {
            if st.get(b"told", b"compact-codex").is_empty() {
                err.extend_from_slice(&cat(&["kit: Codex 的 config.toml 已經有自己的 model_post_turn_compact_threshold_percent：kit 不動它（團隊設的是 ".as_bytes(), &compact, "）\n".as_bytes()]));
                st.set(b"told", b"compact-codex", Some(b"1"));
            }
        } else {
            top.extend_from_slice(&cat(&[b"model_post_turn_compact_threshold_percent = ", &compact, b"\n"]));
        }
    }
    let _ = std::io::stderr().lock().write_all(&err);
    match block_plan(&cfg, TOP_BEGIN, TOP_END, &chomp(top), true) {
        None => {}
        Some(Err(w)) => {
            let _ = std::io::stderr().lock().write_all(&w);
        }
        Some(Ok(n)) => {
            block_put(&cfg, &n);
        }
    }
    Ok(())
}

#[cfg(test)]
mod t {
    #[test]
    fn keeps_codex_tables() {
        let f = std::env::temp_dir().join(format!("kit-keep-{}", std::process::id()));
        crate::nf::write(&f, "a = 1\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.x]\nk = 1\n[projects.\"/p\"]\ntrust_level = \"trusted\"\n\n# agentkit:end\n").unwrap();
        let fb = f.as_os_str().as_encoded_bytes().to_vec();
        let o = super::keep(&fb, None, b"[mcp_servers.x]\nk = 1").unwrap();
        assert_eq!(o, b"a = 1\n\n[projects.\"/p\"]\ntrust_level = \"trusted\"\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.x]\nk = 1\n# agentkit:end\n");
        let _ = crate::nf::remove_file(&f);
    }
}
