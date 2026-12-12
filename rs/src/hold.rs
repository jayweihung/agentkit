//! kit hold KIND NAME [--off] in Rust (#291): state.tsv's held line, (kit-rs's only, its bash went, #357).

use crate::sh::*;
use crate::status::{kit_lib, src_dir, yget};
use crate::task_w::stop;
use crate::Kit;
use std::path::Path;

/// state_set / state_del KIND NAME [DETAIL]: its lines of that kind and name out, DETAIL's added; a temp file moved over it
fn state_put(st: &Path, k: &[u8], n: &[u8], v: Option<&[u8]>) -> bool {
    if v.is_none() && !st.is_file() {
        return true;
    }
    let d = std::fs::read(st).unwrap_or_default();
    let mut o = B::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == k && f.get(1).copied().unwrap_or(b"") == n {
            continue;
        }
        o.extend_from_slice(l);
        o.push(b'\n');
    }
    if let Some(v) = v {
        o.extend_from_slice(&cat(&[k, b"\t", n, b"\t", v, b"\n"]));
    }
    let t = st.with_extension(format!("tsv.{}", std::process::id()));
    std::fs::write(&t, &o).is_ok() && crate::os::private(&t) && std::fs::rename(&t, st).is_ok()
}

const USE: &str = "用法：kit hold rule|skill|mcp|plugin <名字> [--off]";

pub fn main(args: &[B]) -> i32 {
    let (k, n, off) = match args {
        [k, n] => (k, n, false),
        [k, n, o] if o == b"--off" => (k, n, true),
        _ => return stop(false, "usage", USE.as_bytes()),
    };
    let rel: B = match k.as_slice() {
        b"rule" => cat(&[b"/rules/", n, b".md"]),
        b"skill" => cat(&[b"/skills/", n, b"/SKILL.md"]),
        b"mcp" => cat(&[b"/mcp/", n, b".yaml"]),
        b"plugin" => cat(&[b"/plugins/", n, b"/.claude-plugin/plugin.json"]),
        _ => return stop(false, "usage", USE.as_bytes()),
    };
    if n.is_empty() {
        return stop(false, "usage", USE.as_bytes());
    }
    let kit = Kit::from_env();
    if !kit.conf.join("machine.yaml").is_file() {
        return stop(false, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let nf = || stop(false, "not_found", &cat(&["找不到 ".as_bytes(), k, b":", n, "（打 kit list 看有哪些）".as_bytes()]));
    if crate::items::name_out(n) {
        return nf(); // (one that reaches out of its kind's folder)
    }
    let (src, _) = yget(&kit.conf, &kit_lib(), b"sources");
    // (Windows: \ between, canonicalize's \\?\ path takes no /)
    let rel: B = if cfg!(windows) { rel.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect() } else { rel };
    let found = src.split(|&c| c == b'\n').filter(|x| !x.is_empty()).any(|x| p(&cat(&[&pb(&src_dir(x)), &rel])).is_file());
    if !found {
        return nf();
    }
    let st = kit.conf.join("state.tsv");
    let no_write = || stop(false, "no-write", &cat(&["寫不進 ".as_bytes(), &pb(&st)]));
    let key = cat(&[k, b":", n]);
    let msg = if off {
        if !state_put(&st, b"held", &key, None) {
            return no_write();
        }
        cat(&["kit：".as_bytes(), k, b" ", n, " 不再固定，kit sync 會換成來源最新的\n".as_bytes()])
    } else {
        let _ = std::fs::create_dir_all(&kit.conf);
        if !st.exists() && std::fs::write(&st, b"").is_err() {
            return no_write();
        }
        let now = Sh::new(kit.conf.clone()).now().to_string();
        if !state_put(&st, b"held", &key, Some(now.as_bytes())) {
            return no_write();
        }
        cat(&["kit：".as_bytes(), k, b" ", n, " 固定在這台現在用的這一版：kit sync 也不換它；要換：kit sync --only ".as_bytes(), k, b":", n, b"\n"])
    };
    put(false, &msg);
    0
}
