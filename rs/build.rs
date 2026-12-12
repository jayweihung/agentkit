// The commit kit-rs was built from (kit runs it only when that is its own commit): KIT_COMMIT, else git's HEAD here.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-env-changed=KIT_COMMIT");
    let c = std::env::var("KIT_COMMIT").ok().filter(|s| !s.is_empty()).or_else(|| {
        let o = Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
    });
    println!("cargo:rustc-env=KIT_COMMIT={}", c.unwrap_or_else(|| "unknown".into()));
}
