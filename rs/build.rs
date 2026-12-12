// The commit kit-rs was built from (kit runs it only when that is its own commit): KIT_COMMIT, else git's HEAD here.
// KIT_API: unix/kit's (kit.ps1's the same, or no build), for the kit-rs.exe that has no unix/kit beside it to read it from.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-env-changed=KIT_COMMIT");
    let c = std::env::var("KIT_COMMIT").ok().filter(|s| !s.is_empty()).or_else(|| {
        let o = Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
    });
    println!("cargo:rustc-env=KIT_COMMIT={}", c.unwrap_or_else(|| "unknown".into()));
    println!("cargo:rerun-if-changed=../unix/kit");
    println!("cargo:rerun-if-changed=../windows/kit.ps1");
    let line = |f: &str, pre: &str| -> String {
        let t = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        let v = t.lines().find_map(|l| l.strip_prefix(pre)).unwrap_or_else(|| panic!("{f}: no {pre} line"));
        v.trim().trim_matches('\'').to_string()
    };
    let (sh, ps) = (line("../unix/kit", "KIT_API="), line("../windows/kit.ps1", "$script:KitApi = "));
    assert_eq!(sh, ps, "KIT_API in unix/kit and $script:KitApi in windows/kit.ps1 must be the same");
    println!("cargo:rustc-env=KIT_API={sh}");
}
