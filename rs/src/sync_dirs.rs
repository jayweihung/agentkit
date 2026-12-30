//! kit sync's folders with their own (kit add --dir, kit place): unix/kit's dir_lines, dir_mark, placed_file, agent_items,
//! dir_items and dirs_registered, as bash read them. A name with a blank or a wildcard in it is Err (said, exit 1).
use crate::card::B;
use crate::check::Ck;
use crate::llm::Llm;
use std::path::PathBuf;
pub(crate) use crate::sync_codex::dirs_registered;

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
pub(crate) fn bp(b: &[u8]) -> PathBuf {
    crate::sh::p(b)
}
/// the files kit writes in a folder of its own, and the folders they are in (unix/kit's DIR_WRITES)
const DIR_WRITES: [&str; 19] = ["CLAUDE.md", "AGENTS.md", ".mcp.json", ".mcp.json.kit-backup", ".claude", ".claude/settings.local.json", ".claude/settings.local.json.kit-backup", ".claude/skills", ".claude/rules", ".claude-plugin", ".agents", ".agents/skills", ".codex", ".codex/config.toml", ".omp", ".omp/hooks", ".omp/hooks/pre", ".omp/hooks/pre/kit.js", ".omp/plugins"];
/// links_out DIR : the first of DIR_WRITES that is a link out of DIR, or to nothing (kit would write a file elsewhere): what
/// kit says, None: none (#291 action 104; the account's files, often links to dotfiles, are followed as before)
pub(crate) fn links_out(d: &[u8]) -> Option<B> {
    let r = std::fs::canonicalize(bp(d)).ok()?;
    DIR_WRITES.iter().map(|f| crate::sh::join(d, f.as_bytes())).find(|p| {
        std::fs::symlink_metadata(bp(p)).is_ok_and(|m| m.file_type().is_symlink()) && !std::fs::canonicalize(bp(p)).is_ok_and(|t| t != r && t.starts_with(&r))
    }).map(|p| cat(&[&p, " 是連到資料夾外面（或連不到）的連結，kit 不寫資料夾外面的檔：換成一般檔案或拿掉連結再試".as_bytes()]))
}
/// F is there but is not a plain file (a link, a folder): kit neither reads nor writes it
pub(crate) fn odd_file(f: &[u8]) -> bool {
    std::fs::symlink_metadata(bp(f)).is_ok_and(|m| !m.is_file())
}
/// DIR/.agentkit's lines (a CR at the end taken off) that start with one of PRE and have no blank after it (a link: none)
fn marked(d: &[u8], pre: &[&[u8]]) -> Vec<B> {
    let f = crate::sh::join(d, b".agentkit");
    let data = if odd_file(&f) { B::new() } else { crate::nf::read(bp(&f)).unwrap_or_default() };
    let mut o: Vec<B> = Vec::new();
    for l in crate::sync_files::records(&data) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if pre.iter().any(|p| l.len() > p.len() && l.starts_with(p) && !l[p.len()..].contains(&b' ')) && !o.iter().any(|x| x == l) {
            o.push(l.to_vec());
        }
    }
    o
}
/// dir_lines DIR : what the folder's .agentkit has (not:kind:name, kind:name), once each
pub(crate) fn dir_lines(d: &[u8]) -> Vec<B> {
    let ks: [&[u8]; 8] = [b"rule:", b"skill:", b"mcp:", b"plugin:", b"not:rule:", b"not:skill:", b"not:mcp:", b"not:plugin:"];
    marked(d, &ks)
}
/// dir_mark DIR agent|tool : what kit place put there
pub(crate) fn dir_mark(d: &[u8], k: &[u8]) -> B {
    let p = cat(&[k, b":"]);
    marked(d, &[b"agent:", b"tool:"]).into_iter().find_map(|l| l.strip_prefix(p.as_slice()).map(|x| x.to_vec())).unwrap_or_default()
}
/// placed_copy DIR : kit's copy of the agent placed there
pub(crate) fn placed_copy(conf: &[u8], d: &[u8]) -> B {
    // (Windows: kit.ps1's Placed-Copy, its Text-Hash)
    let h = if cfg!(windows) { crate::sha::hash16(d) } else { crate::list::cksum(d).0.to_string() };
    crate::sh::join(&crate::sh::join(conf, b"placed"), format!("{h}.md").as_bytes())
}
/// placed_file DIR : the placed agent's file (its source's, else kit's copy), None: none
pub(crate) fn placed_file(ck: &mut Ck, conf: &[u8], d: &[u8]) -> R<Option<B>> {
    let a = dir_mark(d, b"agent");
    if a.is_empty() {
        return Ok(None);
    }
    if let Some(f) = ck.find_item(b"agent", &a)? {
        if crate::agents::fm_of(&f).1 {
            return Ok(Some(f));
        }
    }
    let c = placed_copy(conf, d);
    Ok(crate::check::is_file(&c).then_some(c))
}
/// $(…) split and globbed as bash does (check.rs bash_words)
pub(crate) fn words(v: &[B]) -> R<Vec<B>> {
    Ok(crate::check::bash_words(&v.join(&b'\n')))
}
/// agent_items FILE : the agent's rules, skills, MCP and plugins a source has, kind:name
pub(crate) fn agent_items(ck: &mut Ck, f: &[u8]) -> R<Vec<B>> {
    let fm = crate::agents::fm_of(f).0;
    let mut o = Vec::new();
    for (k, key) in [(&b"rule"[..], &b"rules"[..]), (b"skill", b"skills"), (b"mcp", b"mcp"), (b"plugin", b"plugins")] {
        for n in words(&crate::agents::fm_val(&fm, key))? {
            if ck.find_item(k, &n)?.is_some() {
                o.push(cat(&[k, b":", &n]));
            }
        }
    }
    Ok(o)
}
/// dir_items DIR : the placed agent's (less the ones taken out), then what was added, once each
pub(crate) fn dir_items(ck: &mut Ck, conf: &[u8], d: &[u8]) -> R<Vec<B>> {
    let ls = dir_lines(d);
    let nots: Vec<&[u8]> = ls.iter().filter_map(|l| l.strip_prefix(b"not:".as_slice())).collect();
    let mut v: Vec<B> = match placed_file(ck, conf, d)? {
        Some(f) => agent_items(ck, &f)?.into_iter().filter(|x| !nots.contains(&x.as_slice())).collect(),
        None => Vec::new(),
    };
    v.extend(ls.iter().filter(|l| !l.starts_with(b"not:")).cloned());
    let mut o: Vec<B> = Vec::new();
    for x in v {
        if x.iter().any(|c| !matches!(c, b' ' | b'\t')) && !o.contains(&x) {
            o.push(x);
        }
    }
    Ok(o)
}

// ---------- kit sync's apply_dir DIR (kit-rs sync-dir DIR): the folder's .agentkit -> the tools' files in it ----------
use crate::items::State;
use crate::sync_files::Paths;
use std::io::Write;

fn say_q(m: &[u8]) {
    if std::env::var_os("QUIET").is_none_or(|v| v.is_empty()) {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
/// dir_kind DIR KIND
fn dk(d: &[u8], k: &[u8]) -> B {
    cat(&[b"dir:", d, b":", k])
}
fn exists(p: &[u8]) -> bool {
    std::fs::symlink_metadata(bp(p)).is_ok()
}
fn rm(p: &[u8]) {
    let _ = crate::nf::remove_file(bp(p));
}
fn doc(f: &[u8]) -> Option<crate::json::Doc> {
    crate::json::Doc::parse(&crate::nf::read(bp(f)).ok()?).ok()
}
/// json_get FILE PATH [SEP] | tr -d blanks
fn jget(f: &[u8], p: &[u8], sep: &[u8]) -> B {
    doc(f).and_then(|d| d.get(p, sep)).unwrap_or_default().into_iter().filter(|c| !b" \t\r\n".contains(c)).collect()
}
/// json_edit FILE OPS [SEP] (Edit: kit's backup first, the file whole)
fn edit(f: &[u8], ops: &[u8], sep: &[u8]) -> R<()> {
    crate::claude::Edit { f: bp(f), code: crate::claude::STOP }.apply_sep(ops, sep)
}
/// claude's folder scope file of DIR: the git repo's top, else DIR, /.claude/settings.local.json
pub(crate) fn claude_local(d: &[u8]) -> B {
    let top = std::process::Command::new("git").arg("-C").arg(bp(d)).args(["rev-parse", "--show-toplevel"]).stderr(std::process::Stdio::null()).output().ok()
        .filter(|o| o.status.success()).map(|o| crate::sync_files::chomp(o.stdout)).unwrap_or_else(|| d.to_vec());
    crate::sh::join(&top, b".claude/settings.local.json")
}
/// prune_empty FILE PATH... : each PATH whose value is [] or {} deleted
pub(crate) fn prune_empty(f: &[u8], ps: &[&[u8]]) {
    if !crate::check::is_file(f) {
        return;
    }
    for p in ps {
        let v = jget(f, p, b"");
        if v == b"[]" || v == b"{}" {
            let _ = edit(f, &cat(&[b"del\t", p, b"\n"]), b"");
        }
    }
}
/// drop_made FILE : a JSON file kit made that is empty again goes away
pub(crate) fn drop_made(st: &State, f: &[u8]) {
    if st.get(b"made", f).is_empty() {
        return;
    }
    if crate::check::is_file(f) && crate::nf::read(bp(f)).is_ok_and(|d| d.iter().filter(|c| !b" \t\r\n".contains(c)).copied().collect::<B>() == b"{}") {
        rm(f);
        rm(&cat(&[f, b".kit-backup"]));
        st.del(b"made", f);
    }
    if !crate::check::is_file(f) {
        st.del(b"made", f);
    }
}
/// json_strs FILE A.B : the strings in the array at A.B, as JSON text
fn json_strs(f: &[u8], p: &[u8]) -> Vec<B> {
    let k: Vec<&[u8]> = p.split(|&c| c == b'.').collect();
    let Ok(d) = crate::nf::read(bp(f)) else { return Vec::new() };
    crate::sh::leaves(&d).into_iter().filter(|(ks, v)| ks.len() == k.len() + 1 && ks.iter().zip(&k).all(|(a, b)| a == b) && v.first() == Some(&b'"')).map(|x| x.1).collect()
}
/// $names split as bash splits them (none glob: checked before)
fn split_w(v: &[B]) -> Vec<B> {
    v.iter().flat_map(|x| x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect::<Vec<_>>()).collect()
}

/// dir_claude_allow DIR NAMES : .claude/settings.local.json enabledMcpjsonServers (one turned off in Claude's /mcp: back on, said)
fn claude_allow(st: &State, d: &[u8], names: &[B]) -> R<()> {
    let f = crate::sh::join(d, b".claude/settings.local.json");
    let (km, ka) = (dk(d, b"mcp"), dk(d, b"allow"));
    let off = json_strs(&f, b"disabledMcpjsonServers");
    let (mut ops, mut add, mut del, mut on) = (B::new(), Vec::new(), Vec::new(), Vec::new());
    for n in split_w(names) {
        if st.get(&km, &n).is_empty() {
            continue;
        }
        if off.contains(&crate::claude::json_str(&n)) {
            ops.extend_from_slice(&cat(&[b"rmstr\tdisabledMcpjsonServers\t", &n, b"\n"]));
            on.push(n.clone());
        }
        if !st.get(&ka, &n).is_empty() {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"addstr\tenabledMcpjsonServers\t", &n, b"\n"]));
        add.push(n);
    }
    for n in st.list(&ka) {
        if names.contains(&n) && !st.get(&km, &n).is_empty() {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"rmstr\tenabledMcpjsonServers\t", &n, b"\n"]));
        del.push(n);
    }
    if !ops.is_empty() {
        if !crate::check::is_file(&f) {
            st.set(b"made", &f, Some(b"1"));
        }
        edit(&f, &ops, b"")?;
        prune_empty(&f, &[b"enabledMcpjsonServers", b"disabledMcpjsonServers"]);
        for n in &add {
            st.set(&ka, n, Some(b"1"));
        }
        for n in &del {
            st.del(&ka, n);
        }
        for n in &on {
            say_q(&cat(&[b"  ", d, " 的 Claude 設定把 MCP ".as_bytes(), n, " 關掉了，kit 已經重新打開（這個資料夾要用它）".as_bytes()]));
        }
    }
    drop_made(st, &f);
    Ok(())
}
/// dir_claude_off DIR NAMES : disabledMcpjsonServers for the .mcp.json copies Claude has from kit's plugin (one already there: yours)
fn claude_off(st: &State, d: &[u8], names: &[B]) -> R<()> {
    let f = crate::sh::join(d, b".claude/settings.local.json");
    let (km, ko) = (dk(d, b"mcp"), dk(d, b"off"));
    let have = json_strs(&f, b"disabledMcpjsonServers");
    let (mut ops, mut add, mut del) = (B::new(), Vec::new(), Vec::new());
    for n in split_w(names) {
        if st.get(&km, &n).is_empty() || !st.get(&ko, &n).is_empty() || have.contains(&crate::claude::json_str(&n)) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"addstr\tdisabledMcpjsonServers\t", &n, b"\n"]));
        add.push(n);
    }
    for n in st.list(&ko) {
        if names.contains(&n) && !st.get(&km, &n).is_empty() {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"rmstr\tdisabledMcpjsonServers\t", &n, b"\n"]));
        del.push(n);
    }
    if !ops.is_empty() {
        if !crate::check::is_file(&f) {
            st.set(b"made", &f, Some(b"1"));
        }
        edit(&f, &ops, b"")?;
        prune_empty(&f, &[b"disabledMcpjsonServers"]);
        for n in &add {
            st.set(&ko, n, Some(b"1"));
        }
        for n in &del {
            st.del(&ko, n);
        }
    }
    drop_made(st, &f);
    Ok(())
}
/// dir_claude_deny DIR RULES : .claude/settings.local.json permissions.deny (one the file already has is yours: never taken out)
fn claude_deny(st: &State, d: &[u8], rules: &[B]) -> R<()> {
    let f = crate::sh::join(d, b".claude/settings.local.json");
    let kd = dk(d, b"deny");
    let have = json_strs(&f, b"permissions.deny");
    let (mut ops, mut add, mut del) = (B::new(), Vec::new(), Vec::new());
    for n in rules.iter().filter(|n| !n.is_empty()) {
        if !st.get(&kd, n).is_empty() || have.contains(&crate::claude::json_str(n)) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"addstr\tpermissions.deny\t", n, b"\n"]));
        add.push(n.clone());
    }
    for n in st.list(&kd).into_iter().filter(|n| !n.is_empty()) {
        if rules.contains(&n) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"rmstr\tpermissions.deny\t", &n, b"\n"]));
        del.push(n);
    }
    if !ops.is_empty() {
        if !crate::check::is_file(&f) {
            st.set(b"made", &f, Some(b"1"));
        }
        edit(&f, &ops, b"")?;
        prune_empty(&f, &[b"permissions.deny", b"permissions"]);
        if !st.get(b"made", &f).is_empty() {
            rm(&cat(&[&f, b".kit-backup"])); // kit made the file: nothing of yours to keep
        }
        for n in &add {
            st.set(&kd, n, Some(b"1"));
        }
        for n in &del {
            st.del(&kd, n);
        }
    }
    drop_made(st, &f);
    Ok(())
}
/// dir_claude_trust DIR : ~/.claude.json trusts the folder while kit has MCP allowed in it; what was there before put back after
fn claude_trust(p: &Paths, st: &State, d: &[u8]) -> R<()> {
    trust(p, st, d, b"claude", mcp_on(st, d), "：Claude 信任這個資料夾了（kit 放的 MCP 開 Claude 就用，不會再問）".as_bytes())
}
/// (#425) kit open's: Claude trusts DIR, a cell's folder kit made (what was there before kept as claude_trust keeps it); a
/// ~/.claude.json that is not JSON left alone (the tool opens all the same)
pub(crate) fn open_trust(d: &[u8]) {
    let p = Paths::from_env();
    if doc(&p.claude_json).is_some() {
        let _ = trust(&p, &State::from_conf(&bp(&p.conf)), d, b"cell", true, b"");
    }
}
/// (#693 12/26) Claude's own "LSP plugin recommendation" menu off (its "Disable all LSP recommendations"): it stood unseen under
/// words in a cell's box, Herdr held 40 messages for it over 2 hours; and plugins here come from kit only
pub(crate) fn no_lsp_menu() {
    let cj = Paths::from_env().claude_json;
    let k = b"lspRecommendationDisabled";
    if doc(&cj).is_some() && jget(&cj, k, b"\x1c") != b"true" {
        let _ = edit(&cj, &cat(&[b"set\t", k, b"\ttrue\n"]), b"\x1c");
    }
}
/// (#425) kit tab rm's: the trust open_trust gave DIR taken back (what was there before put back); while kit has MCP allowed
/// there claude_trust keeps it, and puts that back when the MCP goes
pub(crate) fn close_trust(d: &[u8]) {
    let p = Paths::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let kt = dk(d, b"trust");
    let was = st.get(&kt, b"cell");
    if was.is_empty() {
        return; // (open_trust found it trusted already: nothing of kit's to take back)
    }
    if mcp_on(&st, d) {
        if st.get(&kt, b"claude").is_empty() {
            st.set(&kt, b"claude", Some(&was));
        }
        st.del(&kt, b"cell");
    } else if doc(&p.claude_json).is_some() {
        let _ = trust(&p, &st, d, b"cell", false, b"");
    }
}
fn mcp_on(st: &State, d: &[u8]) -> bool {
    !st.list(&dk(d, b"allow")).is_empty() || !st.list(&dk(d, b"off")).is_empty()
}
/// ~/.claude.json trusts DIR while ON; what was there before (kept as KEY in dir:DIR:trust) put back when not; SAY: said after
/// DIR when it trusts it (empty: nothing)
fn trust(p: &Paths, st: &State, d: &[u8], key: &[u8], on: bool, say: &[u8]) -> R<()> {
    let cj = &p.claude_json;
    let k = b"\x1c";
    let kt = dk(d, b"trust");
    let was = st.get(&kt, key);
    // (Claude on Windows names a folder with / (C:/Users/...), as kit.ps1's Dir-ClaudeTrust)
    let dd: B = if cfg!(windows) { d.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect() } else { d.to_vec() };
    let pp = cat(&[b"projects", k, &dd]);
    let ht = cat(&[&pp, k, b"hasTrustDialogAccepted"]);
    if !crate::check::is_file(cj) {
        return Ok(());
    }
    if on {
        let v = jget(cj, &ht, k);
        if v != b"true" {
            edit(cj, &cat(&[b"set\t", &ht, b"\ttrue\n"]), k)?;
            if was.is_empty() {
                st.set(&kt, key, Some(if v.is_empty() { b"none" } else { &v }));
            }
            if !say.is_empty() {
                say_q(&cat(&[b"  ", d, say]));
            }
        }
    } else if !was.is_empty() {
        let op = if was == b"none" { cat(&[b"del\t", &ht, b"\n"]) } else { cat(&[b"set\t", &ht, b"\t", &was, b"\n"]) };
        edit(cj, &op, k)?;
        if jget(cj, &pp, k) == b"{}" {
            edit(cj, &cat(&[b"del\t", &pp, b"\n"]), k)?; // an entry only kit made
            prune_empty(cj, &[b"projects"]);
        }
        st.del(&kt, key);
    }
    Ok(())
}

/// plugin_copy NAME : kit's copy of the source's plugin, copied again when the source's changed; false: none
fn plugin_copy(ck: &mut Ck, st: &State, conf: &[u8], n: &[u8]) -> R<bool> {
    let r = crate::sh::join(conf, b"plugins");
    let Some(f) = ck.find_item(b"plugin", n)? else {
        warn(&cat(&[b"plugin ", n, b" not found in any source"]));
        return Ok(false);
    };
    let p = f.strip_suffix(b"/.claude-plugin/plugin.json").unwrap_or(&f).to_vec();
    let h = crate::sync_skills::dir_hash(&bp(&p));
    let dst = cat(&[&r, b"/", n]);
    if h == st.get(b"plugin", n) && bp(&dst).is_dir() {
        return Ok(true);
    }
    let _ = crate::nf::remove_dir_all(bp(&dst));
    let ok = crate::nf::create_dir_all(bp(&r)).is_ok() && crate::os::cp_r(&bp(&p), &bp(&dst)) && {
        crate::os::drop_caches(&bp(&dst));
        true
    };
    if !ok {
        warn(&cat(&["沒辦法複製外掛 ".as_bytes(), n, " 到 ".as_bytes(), &r]));
        let _ = crate::nf::remove_dir_all(bp(&dst));
        return Ok(false);
    }
    st.set(b"plugin", n, Some(&h));
    say_q(&cat(&[b"  plugin ", n, " → ".as_bytes(), &r]));
    Ok(true)
}
/// plugin_install TOOL NAME DIR (the tool's folder scope, run in DIR)
fn plugin_install(p: &Paths, t: Llm, n: &[u8], d: &[u8]) -> bool {
    use crate::sync_plugins::run_tool as rt;
    let r = crate::sh::join(&p.conf, b"plugins");
    let at = cat(&[n, b"@kit"]);
    match t {
        Llm::Claude => {
            let ok = rt(None, &[b"claude", b"plugin", b"marketplace", b"add", &r, b"--scope", b"user"]) && rt(None, &[b"claude", b"plugin", b"marketplace", b"update", b"kit"]) && rt(Some(d), &[b"claude", b"plugin", b"install", &at, b"--scope", b"local"]);
            if ok {
                let _ = std::process::Command::new("claude").args(["plugin", "update"]).arg(bp(&at)).args(["--scope", "local", "-y"]).current_dir(bp(d)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
                crate::sync_plugins::chmod_gw(&cat(&[&p.claude_dir, b"/plugins/cache/kit/", n]));
            }
            ok
        }
        Llm::Omp => {
            let upd = std::process::Command::new("omp").args(["plugin", "marketplace", "update", "kit"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
            (upd || rt(None, &[b"omp", b"plugin", b"marketplace", b"add", &r])) && crate::nf::create_dir_all(bp(&crate::sh::join(d, b".omp"))).is_ok() && rt(Some(d), &[b"omp", b"plugin", b"install", &at, b"--scope", b"project", b"--force"])
        }
        Llm::Codex => false, // (the whole account's only: folder_scope)
    }
}
/// dir_plugins DIR : the folder's plugins installed (again when kit's copy changed) or taken out, Claude and omp
fn dir_plugins(ck: &mut Ck, p: &Paths, st: &State, d: &[u8], want: &[B]) -> R<()> {
    let names: Vec<B> = want.iter().filter_map(|x| x.strip_prefix(b"plugin:").map(|y| y.to_vec())).collect();
    for n in &names {
        if st.get(b"plugin", n).is_empty() || crate::sync_files::takes(st, b"plugin", n) {
            plugin_copy(ck, st, &p.conf, n)?;
        }
    }
    let r = crate::sh::join(&p.conf, b"plugins");
    if !names.is_empty() && !crate::sync_plugins::market(st, &r, &st.list(b"plugin")) {
        warn(&cat(&["沒辦法寫 kit 的外掛清單（".as_bytes(), &r, "）".as_bytes()]));
        return Ok(());
    }
    for l in Llm::ALL {
        let Some(scope) = l.folder_scope() else { continue };
        let t = l.bytes();
        let k = dk(d, &cat(&[b"plugin.", t]));
        if (names.is_empty() && st.list(&k).is_empty()) || crate::sh::in_path(l.name()).is_none() {
            continue;
        }
        // its file there, whether the folder that is in is all its plugins', and the folder its scope is
        let (f, own, top) = match l {
            Llm::Claude => {
                let f = claude_local(d);
                let top = f[..f.len() - b"/.claude/settings.local.json".len()].to_vec();
                (f, false, top)
            }
            Llm::Omp => (crate::sh::join(d, b".omp/plugins/installed_plugins.json"), true, d.to_vec()),
            Llm::Codex => continue, // (folder_scope: none)
        };
        let fdir = f[..f.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
        for n in &names {
            let h = st.get(b"plugin", n);
            if h.is_empty() || st.get(&k, n) == h {
                continue;
            }
            let what = if own { &fdir } else { &f };
            let tracked = std::process::Command::new("git").arg("-C").arg(bp(d)).args(["ls-files", "--"]).arg(bp(what)).stderr(std::process::Stdio::null()).output().is_ok_and(|o| o.stdout.iter().any(|c| !c.is_ascii_whitespace()));
            if tracked {
                let key = cat(&[b"plugin:", t, b":", d]);
                if st.get(b"told", &key).is_empty() {
                    warn(&cat(&[d, "：".as_bytes(), t, " 的外掛設定（".as_bytes(), &f, "）git 有記錄，kit 不改它：在這裡開的 ".as_bytes(), t, " 沒有外掛 ".as_bytes(), n]));
                    st.set(b"told", &key, Some(b"1"));
                }
                continue;
            }
            if !exists(&f) && st.list(&k).is_empty() {
                st.set(b"made", &f, Some(b"1"));
            }
            if !plugin_install(p, l, n, d) {
                continue;
            }
            st.set(&k, n, Some(&h));
            if top != d {
                say_q(&cat(&[b"  plugin ", n, " → claude（整個 git repo ".as_bytes(), &top, "：Claude 的資料夾範圍就是整個 repo）".as_bytes()]));
            } else {
                say_q(&cat(&[b"  plugin ", n, " → ".as_bytes(), t, "（只有 ".as_bytes(), d, "）".as_bytes()]));
            }
        }
        for n in st.list(&k) {
            if names.contains(&n) {
                continue;
            }
            let at = cat(&[&n, b"@kit"]);
            if crate::sync_plugins::run_tool(Some(d), &[t, b"plugin", b"uninstall", &at, b"--scope", scope.as_bytes()]) {
                st.del(&k, &n);
                say_q(&cat(&[b"  removed plugin ", &n, " ← ".as_bytes(), t, "（".as_bytes(), d, "）".as_bytes()]));
            }
        }
        if !st.list(&k).is_empty() || st.get(b"made", &f).is_empty() {
            continue;
        }
        if !own {
            prune_empty(&f, &[b"enabledPlugins"]);
            rm(&cat(&[&f, b".kit-backup"]));
            drop_made(st, &f);
            let _ = crate::nf::remove_dir(bp(&fdir));
        } else if jget(&f, b"plugins", b"").len() <= 2 {
            let _ = crate::nf::remove_dir_all(bp(&fdir));
            st.del(b"made", &f);
        }
    }
    Ok(())
}

/// mcp_vars_warn NAMES : each ${VAR} they need that this machine has not set, told once
fn mcp_vars_warn(ck: &mut Ck, st: &State, names: &[B]) -> R<()> {
    for n in split_w(names) {
        let Some(p) = ck.find_item(b"mcp", &n)? else { continue };
        let rows = ck.mcp_info(&p, &n, false)?;
        for l in crate::sync_files::records(&rows) {
            let Some(v) = l.strip_prefix(b"V\t") else { continue };
            for v in v.split(|c| b" \t".contains(c)).filter(|x| !x.is_empty()) {
                let key = cat(&[b"var:", v]);
                if std::env::var_os(std::ffi::OsStr::new(&String::from_utf8_lossy(v).into_owned())).is_some_and(|x| !x.is_empty()) {
                    if !st.get(b"told", &key).is_empty() {
                        st.del(b"told", &key);
                    }
                } else if st.get(b"told", &key).is_empty() {
                    warn(&cat(&[b"MCP ", &n, " 要用環境變數 ".as_bytes(), v, "，這台電腦還沒設定：設定好再重開 agent（只提醒這一次）".as_bytes()]));
                    st.set(b"told", &key, Some(b"1"));
                }
            }
        }
    }
    Ok(())
}
/// set_rules FILE import|inline : the rules between kit's marks
fn set_rules(ck: &mut Ck, st: &State, conf: &[u8], f: &[u8], rules: &[B], import: bool) -> R<()> {
    use crate::sync_files::{block_plan, BEGIN_MARK, END_MARK};
    let mut err = B::new();
    let body = crate::sync_files::chomp(crate::sync_files::rules_body(ck, st, conf, rules, import, &mut err)?);
    let _ = std::io::stderr().lock().write_all(&err);
    match block_plan(f, BEGIN_MARK, END_MARK, &body, false) {
        None => Ok(()),
        Some(Err(w)) => {
            let _ = std::io::stderr().lock().write_all(&w);
            Ok(())
        }
        Some(Ok(n)) => {
            crate::sync_files::block_put(f, &n);
            Ok(())
        }
    }
}
fn lines_in(v: &[B]) -> B {
    // <<< "$x": its lines and a new line
    cat(&[&v.join(&b'\n'), b"\n"])
}

/// dir_items DIR, an item with no name left out (BAD: those); Err: a line of state.tsv's for the folder with no name, or a blank
/// in it (kit writes none: not taken for a name, what it would take away is the whole folder)
pub(crate) fn odd(ck: &mut Ck, conf: &[u8], st: &State, d: &[u8]) -> R<(Vec<B>, Vec<B>)> {
    let named = |x: &B| x[x.iter().position(|&c| c == b':').map_or(0, |i| i + 1)..].iter().any(|c| !b" \t".contains(c));
    let want = dir_items(ck, conf, d)?.into_iter().partition(named);
    if bad_name(st, d).is_none() { Ok(want) } else { Err("sync-odd") }
}
/// the first of state.tsv's lines for folder D whose name is empty or has a blank in it (kit writes none): its kind and name
pub(crate) fn bad_name(st: &State, d: &[u8]) -> Option<(B, B)> {
    let kinds: [&[u8]; 9] = [b"skill", b"skill.agents", b"mcp", b"mcp.claude", b"allow", b"off", b"plugin.claude", b"plugin.omp", b"plugin.codex"];
    let plain = |n: &[u8]| !n.is_empty() && !n.iter().any(|c| b" \t\n".contains(c));
    kinds.iter().find_map(|k| st.list(&dk(d, k)).into_iter().find(|n| !plain(n)).map(|n| (dk(d, k), n)))
}

/// dir_unplace DIR (WANT: dir_items DIR): a folder kit place made becomes a plain one, what it had kept as its own (kit sync,
/// kit add|rm --dir); true: it was one
pub(crate) fn unplace(conf: &[u8], st: &State, d: &[u8], want: &[B]) -> bool {
    let placed = dir_mark(d, b"agent");
    if placed.is_empty() {
        return false;
    }
    let f = crate::sh::join(d, b".agentkit");
    if want.is_empty() {
        rm(&f);
    } else {
        let head = "# kit：這個資料夾自己的規則、skill、MCP、外掛。只有在這裡（含子資料夾）開的 agent 會讀到，整個帳號和別的資料夾不受影響。\n# 用  kit add --dir <資料夾> 種類 名字  /  kit rm --dir …  改。\n";
        if crate::sync_files::put_whole(&bp(&f), &cat(&[head.as_bytes(), &want.join(&b'\n'), b"\n"])).is_err() {
            crate::sync_files::cant_write(&f); // (bash's printf >: the shell's words, it goes on)
        }
    }
    rm(&placed_copy(conf, d));
    st.del(b"told", &cat(&[b"placed:", d]));
    say_q(&cat(&["kit：".as_bytes(), d, " 不再是 agent ".as_bytes(), &placed, "（kit place 拿掉了）：它的規則、技能、MCP 留著，是這個資料夾自己的；要開 ".as_bytes(), &placed, "：kit open <工具> --agent ".as_bytes(), &placed]));
    true
}

/// apply_dir DIR
fn apply_dir(d: &[u8]) -> Result<(), &'static str> {
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let (mut want, bad) = odd(&mut ck, &p.conf, &st, d)?; // (before anything is written)
    for x in bad {
        warn(&cat(&[&crate::sh::join(d, b".agentkit"), " 有一行沒有名字，跳過：".as_bytes(), &x]));
    }
    // ---- dir_unplace
    if unplace(&p.conf, &st, d, &want) {
        want = odd(&mut ck, &p.conf, &st, d)?.0;
    }
    let of = |k: &[u8]| -> Vec<B> { want.iter().filter_map(|x| x.strip_prefix(k).map(|y| y.to_vec())).collect() };
    let (rules, skills, mcps) = (of(b"rule:"), of(b"skill:"), of(b"mcp:"));
    set_rules(&mut ck, &st, &p.conf, &crate::sh::join(d, b"CLAUDE.md"), &rules, true)?;
    crate::sync_skills::sync(&crate::sh::join(d, b".claude/skills"), &dk(d, b"skill"), lines_in(&skills))?;
    let mj = crate::sh::join(d, b".mcp.json");
    if !crate::check::is_file(&mj) && !mcps.is_empty() {
        st.set(b"made", &mj, Some(b"1"));
    }
    crate::sync_mcp::sync(&mj, &dk(d, b"mcp"), &lines_in(&mcps))?;
    mcp_vars_warn(&mut ck, &st, &mcps)?;
    drop_made(&st, &mj);
    let mcp_claude = dk(d, b"mcp.claude");
    if crate::sync_cmcp::mcp_ok(&p, &st) && crate::sync_cmcp::put(&p, &st, &mut ck, &mj, &split_w(&mcps), Some(d))? {
        claude_allow(&st, d, &[])?;
        claude_off(&st, d, &mcps)?;
    } else {
        if !st.list(&mcp_claude).is_empty() {
            crate::sync_cmcp::put(&p, &st, &mut ck, &mj, &[], Some(d))?;
        }
        claude_off(&st, d, &[])?;
        claude_allow(&st, d, &mcps)?;
    }
    claude_trust(&p, &st, d)?;
    // kit's MCP plugin here: the team's MCP denies in its names too (the account's settings have the rest)
    let mut cdeny: Vec<B> = Vec::new();
    if !st.list(&mcp_claude).is_empty() {
        let pn = format!("kit-mcp-{:x}", crate::list::cksum(d).0).into_bytes();
        for r in crate::sync_codex::required_deny(&mut ck)? {
            let mut v = vec![r.clone()];
            if let Some(t) = r.strip_prefix(b"mcp__") {
                v.push(cat(&[b"mcp__plugin_", &pn, b"_", t]));
            }
            for x in v {
                if x.starts_with(b"mcp__plugin_") && x.iter().any(|c| !b" \t".contains(c)) && !cdeny.contains(&x) {
                    cdeny.push(x);
                }
            }
        }
    }
    claude_deny(&st, d, &cdeny)?;
    dir_plugins(&mut ck, &p, &st, d, &want)?;
    // kit's backups of your own files go when kit has nothing left in them
    if st.list(&dk(d, b"mcp")).is_empty() {
        rm(&cat(&[&mj, b".kit-backup"]));
    }
    if [&b"allow"[..], b"off", b"deny"].iter().all(|k| st.list(&dk(d, k)).is_empty()) {
        rm(&crate::sh::join(d, b".claude/settings.local.json.kit-backup"));
    }
    let am = crate::sh::join(d, b"AGENTS.md");
    if p.has_codex() || p.has_omp() || !st.list(&dk(d, b"skill.agents")).is_empty() {
        set_rules(&mut ck, &st, &p.conf, &am, &rules, false)?;
        crate::sync_skills::sync(&crate::sh::join(d, b".agents/skills"), &dk(d, b"skill.agents"), lines_in(&skills))?;
    } else if crate::nf::read(bp(&am)).is_ok_and(|x| crate::sh::index_of(&x, crate::sync_files::BEGIN_MARK).is_some()) {
        set_rules(&mut ck, &st, &p.conf, &am, &rules, false)?; // kit wrote it before (kit place --tool codex did)
    }
    let ct = crate::sh::join(d, b".codex/config.toml");
    if p.has_codex() || crate::check::is_file(&ct) {
        let user = crate::sync_files::toml_user(&ct);
        let mut o = crate::sync_codex::Out::new(State::from_conf(&bp(&p.conf)));
        let blk = crate::sync_codex::mcp_toml(&mut ck, &st, &p.conf, &split_w(&mcps), &user, &mut o)?;
        let _ = std::io::stderr().lock().write_all(&o.err);
        for k in &o.told {
            st.set(b"told", k, Some(b"1"));
        }
        use crate::sync_files::{block_plan, TOML_BEGIN, TOML_END};
        match block_plan(&ct, TOML_BEGIN, TOML_END, &crate::sync_files::chomp(blk), false) {
            None => {}
            Some(Err(w)) => {
                let _ = std::io::stderr().lock().write_all(&w);
            }
            Some(Ok(n)) => {
                crate::sync_files::block_put(&ct, &n);
            }
        }
    }
    let _ = crate::sync_hooks::omp_hook_put(&crate::sh::join(d, b".omp/hooks/pre/kit.js"), b""); // the tool limits kit place put there go
    for x in [".claude/skills", ".agents/skills", ".claude", ".agents", ".codex", ".omp/hooks/pre", ".omp/hooks", ".omp"] {
        let _ = crate::nf::remove_dir(bp(&cat(&[d, b"/", x.as_bytes()])));
    }
    if !ck.err.is_empty() {
        let _ = std::io::stderr().lock().write_all(&ck.err);
    }
    Ok(())
}

/// kit-rs sync-dir DIR : 0 done; 1: said
pub fn dir_main(a: &[B]) -> i32 {
    let [d] = a else { crate::sync_files::bad_call("sync-dir") };
    // (a link out of the folder: said, the folder left as it is, the rest of kit sync done; kit add --dir stops: addrm.rs; t1h's review S1)
    if let Some(m) = links_out(d) {
        crate::sh::put(true, &cat(&[b"kit: ", &m, "（kit sync 這次跳過這個資料夾，其他照做）\n".as_bytes()]));
        return 0;
    }
    match apply_dir(d) {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}
