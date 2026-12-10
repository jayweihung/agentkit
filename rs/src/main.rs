//! kit-rs: what unix/kit runs instead of its own bash for a few commands (it checks --commit first): reads, kit task say/act/new/take/set/done, kit task stopcheck, kit pending add/done/notify and kit event.
//! Exit 3: not done here (unix/kit then does it itself).
use kit_rs::{since_arg, Kit};
use std::io::Write;

fn out(b: &[u8]) -> ! {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(b).and_then(|_| o.flush());
    std::process::exit(0)
}
fn not_here(code: &'static str) -> ! {
    std::process::exit(kit_rs::task_w::fallback(code))
}

fn main() {
    let raw: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_encoded_bytes()).collect();
    if raw.len() >= 2 && raw[0] == b"task" && matches!(raw[1].as_slice(), b"say" | b"act" | b"new" | b"take" | b"set" | b"done") {
        std::process::exit(kit_rs::task_w::main(&raw[1..])); // a write: its words straight out; 3: not done (unix/kit does it)
    }
    if raw.len() >= 2 && raw[0] == b"task" && raw[1] == b"stopcheck" {
        std::process::exit(kit_rs::stop::main(&raw[2..])); // 4: said_nudge left to unix/kit (stop.rs)
    }
    if !raw.is_empty() && raw[0] == b"event" {
        std::process::exit(kit_rs::task_w::event_main(&raw[1..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"add" {
        std::process::exit(kit_rs::task_w::add_main(&raw[2..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"notify" {
        std::process::exit(kit_rs::task_w::notify_main(&raw[2..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"done" {
        std::process::exit(kit_rs::task_w::pending_main(&raw[2..]));
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    // the cards on another machine (office.conf tasks=, TASK_ON; KIT_TASKS_HERE: asked from there): bash forwards it (unix/kit
    // hands these over before it looks, #291; task list --status, pending --lines: kit status's parts, this machine's own)
    let read = matches!(a.as_slice(), ["task", "list" | "show", ..] | ["pending"] | ["pending", "--json"]) && !a.iter().any(|x| matches!(*x, "--status" | "--patrol" | "--autodone"));
    if read && std::env::var_os("KIT_TASKS_HERE").map_or(true, |v| v.is_empty()) {
        let on = a[0] == "task" && std::env::var_os("TASK_ON").is_some_and(|v| !v.is_empty());
        if on || !kit_rs::sh::Sh::new(Kit::from_env().conf).office_get("tasks").is_empty() {
            not_here("far-cards")
        }
    }
    match a.as_slice() {
        ["--commit"] => out(format!("{}\n", env!("KIT_COMMIT")).as_bytes()),
        // kit office patrol's and mine's (unix/kit's TASK_AWK patrol, autodone): TASK_IDLE, TASK_ACTIDLE, TASK_EVS, TASK_DOWN (down_win: from TAB to), TASK_MINE
        ["task", "list", "--patrol"] => {
            let env = |k: &str| std::env::var(k).unwrap_or_default();
            let sec = |k: &str, d: f64| env(k).parse::<f64>().unwrap_or(d);
            let dw = env("TASK_DOWN");
            let down = dw.split_once('\t').map(|(a, b)| (kit_rs::awk::num(a.as_bytes()), kit_rs::awk::num(b.as_bytes())));
            let p = kit_rs::card::Patrol { idle: sec("TASK_IDLE", 7200.0), actidle: sec("TASK_ACTIDLE", 1800.0), evs: env("TASK_EVS").into_bytes(), down, mine: !env("TASK_MINE").is_empty() };
            out(&Kit::from_env().task_patrol(&p))
        }
        ["task", "list", "--autodone"] => out(&Kit::from_env().task_autodone()),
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
                            "--since" => lsn = since_arg(k.now, v).unwrap_or_else(|| not_here("read-since")),
                            _ => not_here("read-usage"),
                        }
                        i += 1;
                    }
                    _ => not_here("read-usage"),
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
                    _ => not_here("read-usage"),
                }
            }
            let (Some(n), true) = (n, json) else { not_here("read-usage") };
            let n = n.trim_start_matches('0');
            let n = if n.is_empty() { "0" } else { n };
            match Kit::from_env().task_show(n.as_bytes()) {
                Some(o) => out(&o),
                None => not_here("read-no-card"),
            }
        }
        ["task", "list", "--status"] => out(&Kit::from_env().task_status(false)),
        ["task", "list", "--status", "--lite"] => out(&Kit::from_env().task_status(true)),
        ["pending", "--lines"] => out(&Kit::from_env().pending_lines()),
        ["pending", "--json"] => out(&Kit::from_env().pend_prune().pending_json()),
        ["pending"] => out(&Kit::from_env().pend_prune().pending_text()),
        _ => not_here("read-usage"),
    }
}
