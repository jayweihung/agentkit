//! kit show mcp NAME (#904): what one MCP server is, for a page that opens it (the phone's list of what an agent uses). How it is
//! reached comes from its yaml in the sources, the environment and headers by name only: a value never leaves the machine. Its tools
//! come from the agent's own conversation, which lists what it was really given: no server started or signed in to for a look.

use crate::check::{yaml, Ck};
use crate::files::{agent, mcp_server, str_end, unesc};
use crate::llm::{does, Llm};
use crate::sh::{self, index_of, json_s, put, B};
use std::io::{Read, Seek, SeekFrom};

const USE: &str = "用法：kit show mcp <名字> [--pid <pid> [--tool claude|codex|omp] [--dir 資料夾]]";
/// a tool's description up to here: some are pages long
const DESC: usize = 600;

/// Each "mcp__SERVER__TOOL" string from S's first one on, up to the ] that ends the list
fn strings(s: &[u8]) -> Vec<&[u8]> {
    let (mut v, mut i) = (Vec::new(), 0);
    while s.get(i) == Some(&b'"') {
        let Some(e) = str_end(s, i + 1) else { break };
        v.push(&s[i + 1..e]);
        i = e + 1 + usize::from(s.get(e + 1) == Some(&b','));
    }
    v
}

/// The tools of the servers a Claude conversation has now: name after mcp__ -> its description when it was sent whole. LOG is the
/// conversation from its last summary on (each one lists the tools anew).
fn tools(log: &[u8]) -> Vec<(B, B)> {
    let mut v: Vec<(B, B)> = Vec::new();
    let mut snap: Vec<B> = Vec::new();
    for l in log.split(|&c| c == b'\n') {
        let Some(at) = index_of(l, b"\"attachment\":{\"type\":\"") else { continue };
        let a = &l[at + 22..];
        let whole = a.starts_with(b"prompt_snapshot\"");
        if a.starts_with(b"deferred_tools_delta\"") {
            let list = |k: &[u8]| index_of(a, k).map(|i| strings(&a[i + k.len()..])).unwrap_or_default();
            for n in list(b"\"addedNames\":[").into_iter().filter_map(|n| n.strip_prefix(b"mcp__")) {
                if !v.iter().any(|x| x.0 == n) {
                    v.push((n.to_vec(), B::new()));
                }
            }
            for n in list(b"\"removedNames\":[").into_iter().filter_map(|n| n.strip_prefix(b"mcp__")) {
                v.retain(|x| x.0 != n);
            }
        } else if whole || a.starts_with(b"deferred_tools_record\"") {
            if whole {
                // a new snapshot is the whole list of the tools sent from the start: one no longer in it is gone
                v.retain(|x| !snap.contains(&x.0));
                snap.clear();
            }
            let pre = b"{\"name\":\"mcp__";
            let mut from = 0;
            while let Some(p) = index_of(&a[from..], pre) {
                let b = from + p + pre.len();
                let Some(e) = str_end(a, b) else { break };
                from = e;
                let mid = b",\"description\":\"";
                let d = if a[e + 1..].starts_with(mid) { str_end(a, e + 1 + mid.len()).map(|z| &a[e + 1 + mid.len()..z]) } else { None };
                let n = a[b..e].to_vec();
                let d = d.map(unesc).unwrap_or_default();
                if whole && !snap.contains(&n) {
                    snap.push(n.clone());
                }
                match v.iter_mut().find(|x| x.0 == n) {
                    Some(x) if !d.is_empty() => x.1 = d,
                    Some(_) => {}
                    None => v.push((n, d)),
                }
            }
        }
    }
    v
}

/// LOG from its last summary on, read from its end: a conversation can be a gigabyte long
fn since_summary(log: &std::path::Path) -> std::io::Result<B> {
    let mut f = crate::nf::File::open(log)?;
    let len = f.metadata()?.len();
    let mut n = 32u64 << 20;
    loop {
        let from = len.saturating_sub(n);
        f.seek(SeekFrom::Start(from))?;
        let mut b = B::new();
        (&mut f).take(len - from).read_to_end(&mut b)?;
        let mark = b"\"subtype\":\"compact_boundary\"";
        if let Some(i) = b.windows(mark.len()).rposition(|w| w == mark) {
            return Ok(b.split_off(i));
        }
        if from == 0 {
            return Ok(b);
        }
        n *= 4;
    }
}

fn cut(d: &[u8]) -> B {
    let t = sh::s(d);
    let t = t.trim();
    match t.char_indices().nth(DESC) {
        Some((i, _)) => format!("{}…", &t[..i]).into_bytes(),
        None => t.as_bytes().to_vec(),
    }
}

/// The yaml of the kit's MCP NAME, its lines
fn conf(name: &[u8]) -> Option<Vec<B>> {
    if name.is_empty() || !name.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-') {
        return None; // (not a name of the kit's: another tool's own server)
    }
    let mut ck = Ck::from_env();
    let dirs = ck.src_dirs_pub().unwrap_or_default();
    let f = dirs.iter().map(|d| [d, &b"/mcp/"[..], name, b".yaml"].concat()).find(|f| sh::p(f).is_file())?;
    Some(yaml(&f, &crate::nf::read(sh::p(&f)).ok()?, false).0)
}

/// kit show mcp NAME [--pid PID [--tool TOOL] [--dir DIR]] [--json]: always JSON
pub fn main(a: &[B]) -> i32 {
    sh::json_out(true);
    let (mut name, mut pid, mut tool, mut dir) = (B::new(), B::new(), B::new(), B::new());
    let mut i = 1;
    while i < a.len() {
        let to = match a[i].as_slice() {
            b"--json" => {
                i += 1;
                continue;
            }
            b"--pid" => &mut pid,
            b"--tool" => &mut tool,
            b"--dir" => &mut dir,
            x if !x.starts_with(b"-") && name.is_empty() => {
                name = x.to_vec();
                i += 1;
                continue;
            }
            _ => return crate::addrm::die(true, "usage", USE.as_bytes()),
        };
        let Some(v) = a.get(i + 1) else { return crate::addrm::die(true, "usage", USE.as_bytes()) };
        *to = v.clone();
        i += 2;
    }
    if a.first().map(|x| x.as_slice()) != Some(b"mcp") || name.is_empty() || !(pid.is_empty() || sh::digits(&pid)) {
        return crate::addrm::die(true, "usage", USE.as_bytes());
    }
    let mut o = [&b"{\"name\": "[..], &json_s(&name)].concat();
    let conf = conf(&name);
    o.extend_from_slice(if conf.is_some() { b", \"in_kit\": true" } else { b", \"in_kit\": false" });
    if let Some(ls) = conf {
        let kv: Vec<(&[u8], &[u8])> = ls.iter().filter_map(|l| l.iter().position(|&c| c == b'\t').map(|t| (&l[..t], &l[t + 1..]))).collect();
        let one = |k: &[u8]| kv.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
        let arr = |v: Vec<&[u8]>| [b"[", v.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]).as_slice(), b"]"].concat();
        let names = |p: &[u8]| arr(kv.iter().filter_map(|x| x.0.strip_prefix(p)).collect());
        for k in ["description", "command", "url"] {
            o.extend_from_slice(&[b", \"", k.as_bytes(), b"\": ", &json_s(one(k.as_bytes()))].concat());
        }
        o.extend_from_slice(&[b", \"args\": ", &arr(kv.iter().filter(|x| x.0 == b"args[]").map(|x| x.1).collect())[..], b", \"env\": ", &names(b"env."), b", \"headers\": ", &names(b"headers.")].concat());
    }
    // tools: null and a note when this conversation can't say
    let (mut list, mut note) = (None, B::new());
    if !pid.is_empty() {
        let ag = agent(&pid, tool, dir);
        note = ag.note;
        if !does(&ag.tool, Llm::logs_tools) {
            if note.is_empty() {
                note = "只有 Claude 的對話紀錄列得出工具".as_bytes().to_vec();
            }
        } else if !ag.log.is_empty() {
            match since_summary(&sh::p(&ag.log)) {
                Ok(log) => {
                    let v: Vec<B> = tools(&log)
                        .iter()
                        .filter_map(|(n, d)| mcp_server(n).filter(|x| x.0 == name).map(|x| (x.1, cut(d))))
                        .map(|(n, d)| [b"{\"name\": ", &json_s(&n)[..], b", \"description\": ", &json_s(&d), b"}"].concat())
                        .collect();
                    if v.is_empty() {
                        note = "這次對話裡沒有它的工具（沒接上，或是加了以後還沒重開）".as_bytes().to_vec();
                    } else {
                        list = Some(v);
                    }
                }
                Err(_) => note = "讀不到這個 Claude 的對話紀錄".as_bytes().to_vec(),
            }
        }
    }
    let t = list.map_or(b"null".to_vec(), |v| [b"[", v.join(&b", "[..]).as_slice(), b"]"].concat());
    o.extend_from_slice(&[b", \"tools\": ", &t[..], b", \"note\": ", &json_s(&note), b"}\n"].concat());
    put(false, &o);
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn the_tools_a_conversation_has_now() {
        let log = [
            r#"{"attachment":{"type":"deferred_tools_delta","addedNames":["CronCreate","mcp__a__one","mcp__a__two","mcp__b__x"],"addedLines":[],"removedNames":[]}}"#,
            r#"{"attachment":{"type":"prompt_snapshot","tools":[{"name":"Read","description":"r"},{"name":"mcp__c__go","description":"goes \"there\"","input_schema":{}},{"name":"mcp__c__old","description":"o"}]}}"#,
            r#"{"message":"{\"attachment\":{\"type\":\"deferred_tools_delta\",\"addedNames\":[\"mcp__evil__x\"]}}"}"#,
            r#"{"attachment":{"type":"deferred_tools_record","entries":[{"name":"mcp__a__two","description":"the second"}]}}"#,
            r#"{"attachment":{"type":"deferred_tools_delta","addedNames":[],"addedLines":[],"removedNames":["mcp__b__x"]}}"#,
            r#"{"attachment":{"type":"prompt_snapshot","tools":[{"name":"mcp__c__go","description":"goes"}]}}"#,
        ]
        .join("\n");
        let got: Vec<(String, String)> = tools(log.as_bytes()).into_iter().map(|(a, b)| (sh::s(&a), sh::s(&b))).collect();
        let want = [("a__one", ""), ("a__two", "the second"), ("c__go", "goes")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(got, want);
    }
}
