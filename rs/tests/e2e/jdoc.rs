//! g7's helpers for dir, list-json and files (not a section: each includes it, #[path = "../jdoc.rs"] mod jdoc;): JSON read
//! as python3's json.load and kit.ps1's JGet read it (pyjson.rs's J), cmp -s, ln -s
#![allow(dead_code)]
use std::path::Path;

#[path = "pyjson.rs"]
mod pyjson;
pub use pyjson::J;

/// jget FILE PATH (json.awk's -v get=PATH, sep ".", or the one given): the value there, compact; None: not there
pub fn jget(f: impl AsRef<Path>, path: &str, sep: char) -> Option<String> {
    Some(J::file(f)?.at(&path.split(sep).collect::<Vec<_>>())?.compact())
}
/// cmp -s A B
pub fn same_bytes(a: impl AsRef<Path>, b: impl AsRef<Path>) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}
/// ln -s TO LINK (Windows: a file link, false when this account may not make one)
pub fn symlink(to: impl AsRef<Path>, l: impl AsRef<Path>) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(to, l).is_ok();
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(to, l).is_ok();
}

/// kit ARGS: its stdout, and its stderr apart (unix: sh's 2>FILE)
#[cfg(unix)]
pub fn kit_err(t: &crate::ctx::Ctx, args: &[&str]) -> (crate::ctx::Out, String) {
    let e = t.dir().join(".kit-err");
    let mut a = vec!["-c", "f=$1; shift; exec \"$@\" 2>\"$f\""];
    let (es, k) = (e.to_string_lossy().into_owned(), t.kit_rs().to_string_lossy().into_owned());
    a.extend(["sh", &es, &k]);
    a.extend(args);
    let o = t.run("sh", &a);
    let err = t.read(&e);
    let _ = std::fs::remove_file(&e);
    (o, err)
}
#[cfg(not(unix))]
pub fn kit_err(t: &crate::ctx::Ctx, args: &[&str]) -> (crate::ctx::Out, String) {
    (t.kit_out(args), String::new())
}
#[cfg(unix)]
pub fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
pub fn chmod(_: &Path, _: u32) {}

/// write an executable script
pub fn wx(t: &crate::ctx::Ctx, p: &Path, text: &str) {
    t.w(p, text);
    #[cfg(unix)]
    chmod(p, 0o755);
}
