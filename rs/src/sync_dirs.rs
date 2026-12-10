//! kit sync's folders with their own (kit add --dir, kit place): unix/kit's dir_lines, dir_mark, placed_file, agent_items,
//! dir_items and dirs_registered, as bash reads them. A name bash would split or glob is Err (exit 3: bash's).
use crate::card::B;
use crate::check::Ck;
use std::path::PathBuf;
pub(crate) use crate::sync_codex::dirs_registered;

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
pub(crate) fn bp(b: &[u8]) -> PathBuf {
    crate::sh::p(b)
}
/// DIR/.agentkit's lines (a CR at the end taken off) that start with one of PRE and have no blank after it
fn marked(d: &[u8], pre: &[&[u8]]) -> Vec<B> {
    let data = std::fs::read(bp(&cat(&[d, b"/.agentkit"]))).unwrap_or_default();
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
    cat(&[conf, b"/placed/", crate::list::cksum(d).0.to_string().as_bytes(), b".md"])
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
/// $(…) split as bash splits it: a word bash would glob is Err
pub(crate) fn words(v: &[B]) -> R<Vec<B>> {
    let mut o = Vec::new();
    for x in v {
        for w in x.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()) {
            if w.iter().any(|c| b"*?[".contains(c)) {
                return Err("sync-odd");
            }
            o.push(w.to_vec());
        }
    }
    Ok(o)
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
