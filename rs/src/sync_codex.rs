//! kit sync's Codex config.toml (apply_claude's part, unix/kit's codex_block and codex_top): kit's block (codex_mcp_toml,
//! codex_trust, codex_sandbox, codex_skills_off), what Codex itself put in it moved out first (codex_keep), what kit wrote
//! kept in codex-block.toml; then the top block (codex_markers, the team's compact). The block is worked out before anything
//! is said or written: what bash would say its own way (an MCP yaml with an error, a name bash splits, globs or reads as
//! a pattern, a package kit installed for it, a folder kit place put an agent in, a machine.yaml with an error) is exit 3.
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::json_str;
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, records, Paths, R, TOML_BEGIN, TOML_END, TOP_BEGIN, TOP_END};

const C: &str = "sync-codex";

/// a name bash keeps as it is in for n in $names and in grep -E / sed patterns
fn plain(n: &[u8]) -> bool {
    !n.is_empty() && n[0] != b'-' && n.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
/// [[:space:]]*
fn sp(l: &[u8]) -> &[u8] {
    let i = l.iter().position(|c| !b" \t\r\x0b\x0c".contains(c)).unwrap_or(l.len());
    &l[i..]
}
/// toml_key
fn toml_key(k: &[u8]) -> B {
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
    let d = std::fs::read(bp(&cat(&[conf, b"/dirs"]))).unwrap_or_default();
    let mut o: Vec<B> = Vec::new();
    for l in records(&d) {
        if l.iter().any(|c| !b" \t".contains(c)) && !o.iter().any(|x| x == l) {
            o.push(l.to_vec());
        }
    }
    o
}
/// dir_lines DIR : .agentkit's item lines (not: too), once each; None: kit place put an agent there (dir_items: bash's)
pub(crate) fn dir_own(d: &[u8]) -> Option<Vec<B>> {
    let f = cat(&[d, b"/.agentkit"]);
    if !is_file(&f) {
        return Some(Vec::new());
    }
    let data = std::fs::read(bp(&f)).unwrap_or_default();
    let mut o: Vec<B> = Vec::new();
    for l in records(&data) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if l.starts_with(b"agent:") && l.len() > 6 && !l.contains(&b' ') {
            return None;
        }
        let r = l.strip_prefix(b"not:").unwrap_or(l);
        let ok = [&b"rule:"[..], b"skill:", b"mcp:", b"plugin:"].iter().any(|k| r.starts_with(k) && r.len() > k.len() && !r[k.len()..].contains(&b' '));
        if ok && !l.starts_with(b"not:") && !o.iter().any(|x| x == l) {
            o.push(l.to_vec());
        }
    }
    Some(o)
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
fn map(l: &[B], key: &[u8]) -> Vec<(B, B)> {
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
fn fields(f: &[u8], n: &[u8], conf: &[u8], o: &mut Out) -> R<Option<Vec<(B, B)>>> {
    use crate::sync_mcp::{home, yget, ylines};
    let l = ylines(f)?;
    let t = yget(&l, b"type").into_iter().next().filter(|t| !t.is_empty()).unwrap_or(b"stdio".to_vec());
    let mut v: Vec<(B, B)> = Vec::new();
    match &t[..] {
        b"sse" => {
            o.told(&cat(&[n, b":sse"]), &cat(&["Codex 不能用 SSE 的 MCP：".as_bytes(), n, " 不放進 Codex（Claude Code 和 omp 照樣有）".as_bytes()]));
            return Ok(None);
        }
        b"http" => {
            let a = yget(&l, b"url").into_iter().next().unwrap_or_default();
            if a.is_empty() {
                o.warn(&cat(&[f, b" has no url"]));
                return Ok(None);
            }
            if has_var(&a) {
                o.told(&cat(&[n, b":url"]), &cat(&["Codex 的網址不能用 ${…}：".as_bytes(), n, " 不放進 Codex".as_bytes()]));
                return Ok(None);
            }
            v.push((b"url".to_vec(), json_str(&a)));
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
    let name = f.rsplit(|&c| c == b'/').next().unwrap_or(b"");
    let name = name.strip_suffix(b".yaml").unwrap_or(name);
    if std::fs::symlink_metadata(bp(&cat(&[conf, b"/mcp-deps/", name]))).is_ok() {
        return Err(C); // (mcp_run: a package kit installed: bash's)
    }
    let h = env("HOME");
    let mut run = B::new();
    for x in yget(&l, b"command").into_iter().take(1).chain(yget(&l, b"args")) {
        run.extend_from_slice(&home(&x, &h));
        run.push(b'\n');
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
    if !names.iter().all(|n| plain(n)) {
        return Err(C);
    }
    let mut b = B::new();
    let mut deny: Option<Vec<B>> = None;
    for n in names {
        let Some(p) = crate::sync_files::item_file(ck, st, conf, b"mcp", n)? else {
            o.warn(&cat(&[b"mcp ", n, b" not found in any source"]));
            continue;
        };
        // grep -qE "^[[:space:]]*\[mcp_servers\.\"?$n\"?[]. ]"
        let mine = user.iter().any(|l| {
            let Some(r) = sp(l).strip_prefix(b"[mcp_servers.") else { return false };
            let r = r.strip_prefix(b"\"").unwrap_or(r);
            let Some(r) = r.strip_prefix(&n[..]) else { return false };
            let r = r.strip_prefix(b"\"").unwrap_or(r);
            matches!(r.first(), Some(b']' | b'.' | b' '))
        });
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
        if deny.is_none() {
            deny = Some(required_deny(ck)?);
        }
        let pre = cat(&[b"mcp__", n, b"__"]);
        let mut tools = Vec::new();
        for d in deny.as_deref().unwrap_or_default() {
            let Some(t) = d.strip_prefix(&pre[..]) else { continue };
            // for t in $(...): split, globbed
            if t.iter().any(|c| b"*?[".contains(c)) {
                return Err(C);
            }
            for w in t.split(|c| b" \t".contains(c)).filter(|w| !w.is_empty()) {
                tools.push(json_str(w));
            }
        }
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
    let d = std::fs::read(bp(f)).ok()?;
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
        Err(c) => crate::task_w::fallback(c),
    }
}

fn run() -> R<()> {
    use crate::sync_files::{block_plan, block_write};
    use std::io::{Read, Write};
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    std::io::stdin().read_to_end(&mut si).map_err(|_| C)?;
    let names: Vec<B> = si.split(|c| b" \t\n".contains(c)).filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect();
    let cfg = cat(&[&p.codex_dir, b"/config.toml"]);
    let ut = env("CODEX_USER_TOML");
    let user = crate::sync_files::toml_user(if ut.is_empty() { &cfg } else { &ut });
    let mut o = Out { err: B::new(), told: Vec::new(), st: State::from_conf(&bp(&p.conf)) };
    let mut blk = mcp_toml(&mut ck, &st, &p.conf, &names, &user, &mut o)?;
    // codex_trust
    let cu = crate::sync_files::toml_user(&cfg);
    let dirs = dirs_registered(&p.conf);
    for d in &dirs {
        let own = dir_own(d).ok_or(C)?;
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
    let note = cat(&[&p.conf, b"/notes"]);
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
    if !ck.err.is_empty() {
        return Err(C);
    }
    let blk = chomp(blk);
    // said and written, in bash's order
    let _ = std::io::stderr().lock().write_all(&o.err);
    for k in &o.told {
        st.set(b"told", k, Some(b"1"));
    }
    if let Some(d) = sand_dir {
        let _ = std::fs::create_dir_all(bp(&d));
    }
    let lastf = cat(&[&p.conf, b"/codex-block.toml"]);
    let last = std::fs::read(bp(&lastf)).ok().filter(|_| is_file(&lastf));
    if let Some(n) = keep(&cfg, last.as_deref(), &blk) {
        block_write(&cfg, &n)?;
        if env("QUIET").is_empty() {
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
        Some(Ok(n)) => {
            block_write(&cfg, &n)?;
            true
        }
    };
    if wrote {
        if blk.is_empty() {
            let _ = std::fs::remove_file(bp(&lastf));
        } else {
            let _ = std::fs::create_dir_all(bp(&p.conf));
            crate::sync_files::put_whole(&bp(&lastf), &cat(&[&blk, b"\n"])).map_err(|_| C)?;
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
        Some(Ok(n)) => block_write(&cfg, &n)?,
    }
    Ok(())
}

#[cfg(test)]
mod t {
    #[test]
    fn keeps_codex_tables() {
        let f = std::env::temp_dir().join(format!("kit-keep-{}", std::process::id()));
        std::fs::write(&f, "a = 1\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.x]\nk = 1\n[projects.\"/p\"]\ntrust_level = \"trusted\"\n\n# agentkit:end\n").unwrap();
        let fb = f.as_os_str().as_encoded_bytes().to_vec();
        let o = super::keep(&fb, None, b"[mcp_servers.x]\nk = 1").unwrap();
        assert_eq!(o, b"a = 1\n\n[projects.\"/p\"]\ntrust_level = \"trusted\"\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.x]\nk = 1\n# agentkit:end\n");
        let _ = std::fs::remove_file(&f);
    }
}
