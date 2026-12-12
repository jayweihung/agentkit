//! kit through unix/kit (bash), as the old sections ran it, for the calls kit-rs still gives back to bash (exit 3: a code of
//! tests/rs-todo.txt, named where it is used). Unix only (kit-rs.exe gives nothing back). shortcut: these go when kit-rs does
//! them or bash is removed; each call then becomes t.kit / t.kit_out.
#![allow(dead_code)]
use crate::ctx::{Ctx, Out};

/// kit ARGS through unix/kit (2>&1)
pub fn kit_sh(t: &Ctx, a: &[&str]) -> Out {
    let k = t.repo().join("unix/kit").to_string_lossy().into_owned();
    t.run("bash", &[&[k.as_str()][..], a].concat())
}
/// kit ARGS's stdout alone through unix/kit (2>/dev/null)
pub fn kit_sh_out(t: &Ctx, a: &[&str]) -> Out {
    let k = t.repo().join("unix/kit").to_string_lossy().into_owned();
    t.run("bash", &[&["-c", "exec bash \"$0\" \"$@\" 2>/dev/null", k.as_str()][..], a].concat())
}
