//! kit tab list (#291): the tabs kit opened ($KIT_CONF/tabs/<id>/tab.tsv), the bytes unix/kit's cmd_tab list prints.

use crate::sh::{self, json_s, lines, B};
#[cfg(windows)]
use std::path::PathBuf;

/// (Windows) kit.ps1's $KitLib: the folder of the kit.ps1 that kit.cmd or it handed this over beside (KIT_RS_PS1), else
/// kit-rs.exe's own (lib\ of an installed kit, both there)
#[cfg(windows)]
pub fn ps_lib() -> Option<PathBuf> {
    let f = std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
    f.parent().map(|p| p.to_path_buf())
}
/// what programs read (kit api), as unix/kit's KIT_API and kit.ps1's $script:KitApi (tests/sh/rs-win.sh checks the three are the same)
pub const KIT_API: &str = "1.78";
/// KIT_VERSION (in kit's folder, status.rs's kit_lib; Windows: ps_lib), KIT_API
pub fn version_api() -> (B, B) {
    #[cfg(windows)]
    let lib = ps_lib().unwrap_or_default();
    #[cfg(not(windows))]
    let lib = crate::status::kit_lib();
    let mut v = crate::nf::read(lib.join("VERSION")).or_else(|_| crate::nf::read(lib.join("../VERSION"))).unwrap_or_else(|_| b"dev".to_vec());
    #[cfg(windows)]
    v.retain(|&c| c != b'\r'); // (kit.ps1's .Trim(): a CR LF file's CR too)
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    (v, KIT_API.as_bytes().to_vec())
}

/// tab_get TABDIR KEY : the first KEY line's value
fn get(d: &[u8], k: &[u8]) -> B {
    lines(d).find_map(|l| {
        let mut f = l.split(|&c| c == b'\t');
        (f.next() == Some(k)).then(|| f.next().unwrap_or(b"").to_vec())
    })
    .unwrap_or_default()
}
fn null_or(o: &mut B, s: &[u8]) {
    if s.is_empty() {
        o.extend_from_slice(b"null");
    } else {
        o.extend_from_slice(&json_s(s));
    }
}

/// kit tab list [--json]: 0 done; 3: not here (words it does not take, kit not set up)
pub fn list_main(a: &[&str]) -> i32 {
    let mut json = false;
    for x in a {
        match *x {
            "--json" => json = true,
            _ => return crate::agents::die(a.contains(&"--json"), "usage", crate::agents::TUSE.as_bytes()),
        }
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return crate::agents::die(json, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let (ver, api) = if json { version_api() } else { (B::new(), B::new()) };
    let mut ids: Vec<B> = crate::nf::read_dir(k.conf.join("tabs"))
        .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| !n.starts_with(b".")).collect())
        .unwrap_or_default();
    ids.sort();
    let (mut o, mut out) = (B::new(), B::new());
    for id in ids {
        let f = k.conf.join("tabs").join(sh::p(&id)).join("tab.tsv");
        if !f.is_file() {
            continue;
        }
        let d = crate::nf::read(&f).unwrap_or_default();
        let n = lines(&d).filter(|l| l.split(|&c| c == b'\t').next() == Some(b"item")).count();
        let live = crate::agents::tab_alive(&d);
        if json {
            if !out.is_empty() {
                out.push(b',');
            }
            out.extend_from_slice(b"\n  {\"tab\": ");
            out.extend_from_slice(&json_s(&id));
            for (key, lab) in [(&b"tool"[..], &b"tool"[..]), (b"agent", b"agent"), (b"dir", b"dir")] {
                out.extend_from_slice(&[b", \"", lab, b"\": "].concat());
                null_or(&mut out, &get(&d, key));
            }
            let m = get(&d, b"made");
            out.extend_from_slice(b", \"made\": ");
            out.extend_from_slice(if m.is_empty() { b"0" } else { &m });
            out.extend_from_slice(format!(", \"live\": {live}, \"items\": {n}}}").as_bytes());
        } else {
            let ag = get(&d, b"agent");
            // (#1536: which GPTs are in no sandbox)
            #[cfg(unix)]
            let open = crate::left::is_open(&crate::sh::Sh::new(k.conf.clone()), &id);
            #[cfg(not(unix))]
            let open = false;
            o.extend_from_slice(&[&id[..], b"\t", &get(&d, b"tool"), b"\t", if ag.is_empty() { b"-" } else { &ag }, b"\t", &get(&d, b"dir"), b"\t"].concat());
            o.extend_from_slice(format!("{n} 項{}{}\n", if live { "" } else { "（沒在跑）" }, if open { "（GPT，不關沙箱）" } else { "" }).as_bytes());
        }
    }
    if json {
        let nl: &[u8] = if out.is_empty() { b"" } else { b"\n" };
        let parts: [&[u8]; 8] = [b"{\"kit\": ", &json_s(&ver), b", \"api\": ", &json_s(&api), b", \"tabs\": [", &out, nl, b"]}\n"];
        o = parts.concat();
    }
    sh::put(false, &o);
    0
}
