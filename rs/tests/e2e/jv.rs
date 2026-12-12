// What the office, note, context and mcp sections share (each: `#[allow(dead_code)] mod jv { include!("../jv.rs"); }`): a JSON value to assert
// on as the old sections' python did (mj: d == {...}, an object's keys in any order), kit's stdout alone, kit run in a folder.
// (J, jp, jf, path_with: ctx's, the same)
use crate::ctx::{Ctx, Out};
use std::path::Path;

#[allow(unused_imports)]
pub use crate::ctx::{jf, jp, J};

/// kit run in folder D (the old sections' ( cd D && kit ... ), 2>&1)
pub fn kin(t: &mut Ctx, d: &Path, a: &[&str]) -> Out {
    t.cd(d);
    t.kit(a)
}
/// ... its stdout alone (2>/dev/null: what a program reads)
pub fn kin_out(t: &mut Ctx, d: &Path, a: &[&str]) -> Out {
    t.cd(d);
    t.kit_out(a)
}
/// kit run in folder D, PATH only folders P, the section's bin and fakes (Ctx::kit_path; the old PATH="$FHC:$PATH": P with the
/// runner's PATH after it), 2>&1
pub fn kin_path(t: &mut Ctx, d: &Path, p: &[&Path], a: &[&str]) -> Out {
    t.cd(d);
    t.kit_path(p, a)
}
/// ... its stdout alone
pub fn kin_path_out(t: &mut Ctx, d: &Path, p: &[&Path], a: &[&str]) -> Out {
    t.cd(d);
    t.kit_path_out(p, a)
}
/// a file's lines (none: no file)
pub fn flines(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(String::from).collect()
}
/// cut -f F1,F2… of a tab line (1-based), joined by tabs
pub fn cut(l: &str, f: &[usize]) -> String {
    let v: Vec<&str> = l.split('\t').collect();
    f.iter().filter_map(|&k| v.get(k - 1).copied()).collect::<Vec<_>>().join("\t")
}
/// another program P run in folder D with the section's environment (kit's own: an agent above kit, `sh -c`)
pub fn run_in(t: &mut Ctx, d: &Path, p: &str, a: &[&str]) -> Out {
    t.cd(d);
    t.run(p, a)
}
