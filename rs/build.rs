// The commit kit-rs was built from (kit runs it only when that is its own commit): KIT_COMMIT, else git's HEAD here.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-env-changed=KIT_COMMIT");
    let c = std::env::var("KIT_COMMIT").ok().filter(|s| !s.is_empty()).or_else(|| {
        let o = Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
    });
    println!("cargo:rustc-env=KIT_COMMIT={}", c.unwrap_or_else(|| "unknown".into()));
    e2e_sections();
}

// The e2e runner's sections (tests/e2e: cargo test --release --test e2e): every tests/e2e/sec/<name>.rs (its pub fn run(&mut Ctx)),
// listed here so a section is added by adding its file alone (no shared list to edit); its name: the file's, _ as -
fn e2e_sections() {
    println!("cargo:rerun-if-changed=tests/e2e/sec");
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("tests/e2e/sec");
    let mut v: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()?.strip_suffix(".rs").map(String::from)).collect();
    v.sort();
    let mut s = String::new();
    for n in &v {
        s += &format!("#[path = {:?}]\npub mod {n};\n", dir.join(format!("{n}.rs")));
    }
    s += "pub const ALL: &[(&str, fn(&mut crate::ctx::Ctx))] = &[\n";
    for n in &v {
        s += &format!("    ({:?}, {n}::run),\n", n.replace('_', "-"));
    }
    s += "];\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("e2e_sections.rs"), s).unwrap();
}
