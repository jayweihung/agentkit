//! kit hold KIND NAME [--off] in Rust (#291): state.tsv's held line, as unix/kit's cmd_hold and state_set / state_del write it.
//! Exit 3 (nothing written or said): words it does not take, no machine.yaml, an item no source has (bash says why).

use crate::sh::*;
use crate::status::{kit_lib, src_dir, yget};
use crate::task_w::fallback;
use crate::Kit;
use std::path::Path;

/// state_set / state_del KIND NAME [DETAIL]: its lines of that kind and name out, DETAIL's added; a temp file moved over it
fn state_put(st: &Path, k: &[u8], n: &[u8], v: Option<&[u8]>) -> bool {
    use std::os::unix::fs::PermissionsExt;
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
    std::fs::write(&t, &o).is_ok() && std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o600)).is_ok() && std::fs::rename(&t, st).is_ok()
}

pub fn main(args: &[B]) -> i32 {
    let (k, n, off) = match args {
        [k, n] => (k, n, false),
        [k, n, o] if o == b"--off" => (k, n, true),
        _ => return fallback("hold-other"),
    };
    let rel: B = match k.as_slice() {
        b"rule" => cat(&[b"/rules/", n, b".md"]),
        b"skill" => cat(&[b"/skills/", n, b"/SKILL.md"]),
        b"mcp" => cat(&[b"/mcp/", n, b".yaml"]),
        b"plugin" => cat(&[b"/plugins/", n, b"/.claude-plugin/plugin.json"]),
        _ => return fallback("hold-other"),
    };
    if n.is_empty() {
        return fallback("hold-other");
    }
    let kit = Kit::from_env();
    if !kit.conf.join("machine.yaml").is_file() {
        return fallback("hold-other");
    }
    let (src, _) = yget(&kit.conf, &kit_lib(), b"sources");
    let found = src.split(|&c| c == b'\n').filter(|x| !x.is_empty()).any(|x| p(&cat(&[&pb(&src_dir(x)), &rel])).is_file());
    if !found {
        return fallback("hold-other");
    }
    let st = kit.conf.join("state.tsv");
    let key = cat(&[k, b":", n]);
    let msg = if off {
        if !state_put(&st, b"held", &key, None) {
            return fallback("hold-other");
        }
        cat(&["kit：".as_bytes(), k, b" ", n, " 不再固定，kit sync 會換成來源最新的\n".as_bytes()])
    } else {
        let _ = std::fs::create_dir_all(&kit.conf);
        if !st.exists() && std::fs::write(&st, b"").is_err() {
            return fallback("hold-other");
        }
        let now = Sh::new(kit.conf.clone()).now().to_string();
        if !state_put(&st, b"held", &key, Some(now.as_bytes())) {
            return fallback("hold-other");
        }
        cat(&["kit：".as_bytes(), k, b" ", n, " 固定在這台現在用的這一版：kit sync 也不換它；要換：kit sync --only ".as_bytes(), k, b":", n, b"\n"])
    };
    put(false, &msg);
    0
}
