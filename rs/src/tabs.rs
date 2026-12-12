//! kit tab list (#291): the tabs kit opened ($KIT_CONF/tabs/<id>/tab.tsv), the bytes unix/kit's cmd_tab list prints.

use crate::sh::{self, json_s, lines, B};
use crate::task_w::fallback;
use std::path::PathBuf;

/// KIT_LIB as unix/kit works it out from $0 (KIT_RS_SH): its folder, else the folder of what it links to
#[cfg(not(windows))]
fn kit_lib() -> Option<PathBuf> {
    let s = std::env::var_os("KIT_RS_SH").filter(|v| !v.is_empty())?;
    let p = PathBuf::from(s);
    let d = p.parent().map(|d| if d.as_os_str().is_empty() { PathBuf::from(".") } else { d.to_path_buf() })?;
    if d.join("json.awk").is_file() {
        return Some(d);
    }
    let l = std::fs::read_link(&p).ok().map(|t| if t.is_absolute() { t } else { d.join(t) }).unwrap_or(p);
    l.parent().map(|d| d.to_path_buf())
}
/// (Windows) kit.ps1's $KitLib: the folder of the kit.ps1 that kit.cmd or it handed this over beside (KIT_RS_PS1), else
/// kit-rs.exe's own (lib\ of an installed kit, both there)
#[cfg(windows)]
pub fn ps_lib() -> Option<PathBuf> {
    let f = std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
    f.parent().map(|p| p.to_path_buf())
}
/// what programs read (kit api), as unix/kit's KIT_API and kit.ps1's $script:KitApi (tests/sh/rs-win.sh checks the three are the same)
pub const KIT_API: &str = "1.69";
/// KIT_VERSION, KIT_API of that unix/kit (KIT_API: kit-rs's own, the same); Windows: of ps_lib, as kit.ps1's
pub fn version_api() -> Option<(B, B)> {
    #[cfg(windows)]
    let lib = ps_lib()?;
    #[cfg(not(windows))]
    let lib = kit_lib()?;
    #[cfg(not(windows))]
    std::path::Path::new(&std::env::var_os("KIT_RS_SH")?).is_file().then_some(())?; // (no unix/kit there: bash's, as before)
    let mut v = std::fs::read(lib.join("VERSION")).or_else(|_| std::fs::read(lib.join("../VERSION"))).unwrap_or_else(|_| b"dev".to_vec());
    #[cfg(windows)]
    v.retain(|&c| c != b'\r'); // (kit.ps1's .Trim(): a CR LF file's CR too)
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    Some((v, KIT_API.as_bytes().to_vec()))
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
            _ => return fallback("tab-odd"),
        }
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        #[cfg(windows)]
        {
            // (kit.ps1's Need-Init; bash's own words elsewhere)
            sh::put(true, "kit: 還沒設定：先打  kit init <網址或資料夾>\n".as_bytes());
            if json {
                sh::put(false, "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}\n".as_bytes());
            }
            return 1;
        }
        #[cfg(not(windows))]
        return fallback("tab-odd");
    }
    let Some((ver, api)) = (if json { version_api() } else { Some((B::new(), B::new())) }) else { return fallback("tab-odd") };
    let mut ids: Vec<B> = std::fs::read_dir(k.conf.join("tabs"))
        .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| !n.starts_with(b".")).collect())
        .unwrap_or_default();
    ids.sort();
    let (mut o, mut out) = (B::new(), B::new());
    for id in ids {
        let f = k.conf.join("tabs").join(sh::p(&id)).join("tab.tsv");
        if !f.is_file() {
            continue;
        }
        let d = std::fs::read(&f).unwrap_or_default();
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
            o.extend_from_slice(&[&id[..], b"\t", &get(&d, b"tool"), b"\t", if ag.is_empty() { b"-" } else { &ag }, b"\t", &get(&d, b"dir"), b"\t"].concat());
            o.extend_from_slice(format!("{n} 項{}\n", if live { "" } else { "（沒在跑）" }).as_bytes());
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
