//! kit-rs: what unix/kit runs instead of its own bash for a few commands (it checks --commit first): reads, and kit task say/act/new/take/set/done.
//! Exit 3: not done here (unix/kit then does it itself).
use kit_rs::{since_arg, Kit};
use std::io::Write;

fn out(b: &[u8]) -> ! {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(b).and_then(|_| o.flush());
    std::process::exit(0)
}
fn not_here(why: &str) -> ! {
    eprintln!("kit-rs: {why}");
    std::process::exit(3)
}

fn main() {
    let raw: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_encoded_bytes()).collect();
    if raw.len() >= 2 && raw[0] == b"task" && matches!(raw[1].as_slice(), b"say" | b"act" | b"new" | b"take" | b"set" | b"done") {
        std::process::exit(kit_rs::task_w::main(&raw[1..])); // a write: its words straight out; 3: not done (unix/kit does it)
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"done" {
        std::process::exit(kit_rs::task_w::pending_main(&raw[2..]));
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["--commit"] => out(format!("{}\n", env!("KIT_COMMIT")).as_bytes()),
        ["task", "list", rest @ ..] if !rest.contains(&"--status") => {
            let k = Kit::from_env();
            let (mut json, mut all, mut find, mut lst, mut lsn) = (false, false, "", "", String::new());
            let mut i = 0;
            while i < rest.len() {
                match rest[i] {
                    "--json" => json = true,
                    "--all" => all = true,
                    "--find" | "--state" | "--since" if i + 1 < rest.len() => {
                        let v = rest[i + 1];
                        match rest[i] {
                            "--find" => find = v,
                            "--state" if matches!(v, "new" | "doing" | "review" | "verify" | "done") => lst = v,
                            "--since" => lsn = since_arg(k.now, v).unwrap_or_else(|| not_here("--since")),
                            _ => not_here("usage"),
                        }
                        i += 1;
                    }
                    _ => not_here("usage"),
                }
                i += 1;
            }
            out(&k.task_list(json, all, find.as_bytes(), lst.as_bytes(), lsn.as_bytes()))
        }
        ["task", "show", rest @ ..] => {
            let (mut n, mut json) = (None, false);
            for x in rest {
                match *x {
                    "--json" => json = true,
                    "--all" => {}
                    v if n.is_none() && !v.is_empty() && v.len() <= 9 && v.bytes().all(|c| c.is_ascii_digit()) => n = Some(v),
                    _ => not_here("usage"),
                }
            }
            let (Some(n), true) = (n, json) else { not_here("usage") };
            let n = n.trim_start_matches('0');
            let n = if n.is_empty() { "0" } else { n };
            match Kit::from_env().task_show(n.as_bytes()) {
                Some(o) => out(&o),
                None => not_here("no such card"),
            }
        }
        ["task", "list", "--status"] => out(&Kit::from_env().task_status(false)),
        ["task", "list", "--status", "--lite"] => out(&Kit::from_env().task_status(true)),
        ["pending", "--lines"] => out(&Kit::from_env().pending_lines()),
        ["pending", "--json"] => out(&Kit::from_env().pending_json()),
        _ => not_here("usage: kit-rs --commit | task list [--json] [--all] [--find X] [--state S] [--since D] | task show N --json | pending --json | task say|act|new|take|set|done ...; kit status's parts: task list --status [--lite] | pending --lines"),
    }
}
