//! The programs kit starts that a section fakes (hc, codex, claude): the runner's own exe, under that name in a folder on the
//! section's PATH (unix: a link to it; Windows: a hard link or copy, NAME.exe), with NAME.fake next to it saying how it acts:
//! its first line a behaviour below, the second what that one needs. No sh script, no .cmd, no PowerShell started per call.
//! Each behaviour does what the script it replaces did (lib.sh's stubs, its task_setup's hc; lib.ps1's Task-Setup hc and
//! win-same-c's), the Windows ones' lines ending in CR LF as PowerShell's WriteLine did.
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const NAMES: &[&str] = &["hc", "codex", "claude", "ssh"];

/// NAME in folder DIR acting as BEHAVIOUR (ARG: what it needs, a line)
pub fn place(dir: &Path, name: &str, behaviour: &str, arg: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(format!("{name}.fake")), format!("{behaviour}\n{arg}\n"))?;
    let me = std::env::current_exe()?;
    let to = dir.join(if cfg!(windows) { format!("{name}.exe") } else { name.to_string() });
    let _ = std::fs::remove_file(&to); // (never written through: a link there is the runner itself)
    #[cfg(unix)]
    return std::os::unix::fs::symlink(&me, &to);
    #[cfg(not(unix))]
    return std::fs::hard_link(&me, &to).or_else(|_| std::fs::copy(&me, &to).map(|_| ()));
}

/// started as a fake (its name one of NAMES, its NAME.fake found): what it does, its exit code; None: the runner
pub fn run() -> Option<i32> {
    let a0 = PathBuf::from(std::env::args_os().next()?);
    let me = if cfg!(windows) { std::env::current_exe().ok()? } else { a0.clone() };
    let name = me.file_stem()?.to_str()?.to_ascii_lowercase();
    if !NAMES.contains(&name.as_str()) {
        return None;
    }
    // the folder it was found in: Windows' exe is a copy (its own path); unix: argv[0]'s folder, or the first on PATH with NAME.fake
    let dir = if cfg!(windows) || a0.components().count() > 1 {
        me.parent()?.to_path_buf()
    } else {
        std::env::split_paths(&std::env::var_os("PATH")?).find(|d| d.join(&name).exists() && d.join(format!("{name}.fake")).is_file())?
    };
    let conf = std::fs::read_to_string(dir.join(format!("{name}.fake"))).ok()?;
    let mut l = conf.lines();
    let (how, arg) = (l.next().unwrap_or(""), l.next().unwrap_or(""));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nl = if cfg!(windows) { "\r\n" } else { "\n" };
    let out = |s: &str| {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(s.as_bytes()).and_then(|_| o.flush());
    };
    Some(match how {
        // Herdr's hc here knows of no terminal
        "hc-none" => 1,
        // task_setup's: --help says --ttl (sh: the words ending in it; Windows: one of them), ls its ls.json, the rest logged (the
        // first " HH:MM " out; sh: of each line) and {"queued":true}
        "hc-task" => {
            let j = args.join(" ");
            if if cfg!(windows) { args.iter().any(|a| a == "--help") } else { j.ends_with("--help") } {
                // ($FH/tiers there: what else it takes)
                out(&format!("--ttl{}{nl}", std::fs::read_to_string(Path::new(arg).join("tiers")).unwrap_or_default()));
                return Some(0);
            }
            if args.first().is_some_and(|a| a == "ls") {
                out(&std::fs::read_to_string(Path::new(arg).join("ls.json")).unwrap_or_else(|_| format!("{{}}{nl}")));
                return Some(0);
            }
            // ($FH/get/<address, its / as _>.json: that terminal, #1278)
            if let ("get", Some(t)) = (args[0].as_str(), args.get(1)) {
                if let Ok(x) = std::fs::read_to_string(Path::new(arg).join("get").join(format!("{}.json", t.replace('/', "_")))) {
                    out(&x);
                    return Some(0);
                }
            }
            let line = if cfg!(windows) { no_time(&j) } else { j.split('\n').map(no_time).collect::<Vec<_>>().join("\n") };
            // ($FH/as there: which terminal it is sent as, hc's <hc from=…> around it, #641)
            let line = if Path::new(arg).join("as").exists() { format!("{line} [as {}]", std::env::var("HC_TERMINAL_ID").unwrap_or_default()) } else { line };
            append(&Path::new(arg).join("log"), &format!("{line}\n"));
            // ($FH/state there: a terminal at that state, report sets it; read: $FH/screens, a line a call, the last one kept;
            // $FH/miss: a digit a get, 1 gives nothing)
            let state = Path::new(arg).join("state");
            if state.exists() {
                match args.first().map(String::as_str) {
                    Some("report") => {
                        let _ = std::fs::write(&state, args.get(1).map_or("", String::as_str));
                    }
                    Some("get") => {
                        let f = Path::new(arg).join("miss");
                        let m = std::fs::read_to_string(&f).unwrap_or_default();
                        if !m.is_empty() {
                            let _ = std::fs::write(&f, &m[1..]);
                        }
                        if m.starts_with('1') {
                            return Some(1);
                        }
                        out(&format!("{{\"state\":\"live\",\"status\":{{\"state\":\"{}\"}}}}{nl}", std::fs::read_to_string(&state).unwrap_or_default()));
                        return Some(0);
                    }
                    Some("read") => {
                        let f = Path::new(arg).join("screens");
                        let s = std::fs::read_to_string(&f).unwrap_or_default();
                        let (one, rest) = s.split_once('\n').unwrap_or((&s, ""));
                        out(&format!("{one}{nl}"));
                        if !rest.is_empty() {
                            let _ = std::fs::write(&f, rest);
                        }
                        return Some(0);
                    }
                    _ => {}
                }
            }
            // ($FH/tell there, #1303: put keeps a copy of the file in $FH/put, each $FH/get/X.next in X's place after it; send went in at
            // once, or as the file's word has it)
            if let Ok(how) = std::fs::read_to_string(Path::new(arg).join("tell")) {
                match (args[0].as_str(), how.as_str()) {
                    ("put", _) => {
                        let f = PathBuf::from(args.last().cloned().unwrap_or_default());
                        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let _ = std::fs::create_dir_all(Path::new(arg).join("put"));
                        let n = std::fs::copy(&f, Path::new(arg).join("put").join(&name)).unwrap_or(0);
                        for e in std::fs::read_dir(Path::new(arg).join("get")).into_iter().flatten().flatten() {
                            if let Some(x) = e.path().to_string_lossy().strip_suffix(".next") {
                                let _ = std::fs::rename(e.path(), x);
                            }
                        }
                        out(&format!("{{\"bytes\":{},\"path\":\"/there/{name}\"}}{nl}", if how == "short" { n - 1 } else { n }));
                        return Some(0);
                    }
                    ("send", "slow") => std::thread::sleep(std::time::Duration::from_secs(30)),
                    ("send", "queued") => {}
                    ("send", "denied" | "cancelled") => {
                        out(&format!("{{\"error\":{{\"kind\":\"{how}\",\"message\":\"no\"}}}}{nl}"));
                        return Some(1);
                    }
                    ("send", _) => {
                        out(&format!("{{\"started\":true,\"status\":\"idle\",\"turn\":4}}{nl}"));
                        return Some(0);
                    }
                    _ => {}
                }
            }
            // ($FH/typing there: he is typing in that terminal, a send --now waits)
            if args.iter().any(|a| a == "--now") && Path::new(arg).join("typing").exists() {
                std::thread::sleep(std::time::Duration::from_secs(30));
            }
            if args.first().map(String::as_str) == Some("send") && Path::new(arg).join("refuse").exists() {
                let _ = write!(std::io::stderr(), "refused: a root terminal{nl}");
                return Some(1);
            }
            out(&format!("{{\"queued\":true}}{nl}"));
            0
        }
        // hc_there's: a command on another machine. Logged (| between the words) to $FH/log; FHRC: "no route" and that exit
        // code; else "there: " and the words after -- and the machine
        "hc-there" => {
            let fh = std::env::var_os("FH").map(PathBuf::from).unwrap_or_default();
            append(&fh.join("log"), &format!("{}\n", args.join("|")));
            if let Some(rc) = std::env::var("FHRC").ok().filter(|v| !v.is_empty()) {
                let _ = write!(std::io::stderr(), "no route{nl}");
                return Some(rc.trim().parse().unwrap_or(1));
            }
            let k = args.iter().position(|a| a == "--").map(|i| i + 2).unwrap_or(1);
            out(&format!("there: {}{nl}", args.get(k..).unwrap_or(&[]).join(" ")));
            0
        }
        // (#492 action 318) ssh to a forced command (home's kit-relay): its arguments logged (| between them) in ARG; FSRC set:
        // the relay's refusal on stderr and that exit code; else "relayed: " and the line it was given (the last argument)
        "ssh-relay" => {
            append(Path::new(arg), &format!("{}\n", args.join("|")));
            if let Some(rc) = std::env::var("FSRC").ok().filter(|v| !v.is_empty()) {
                let _ = write!(std::io::stderr(), "kit-relay: 拒絕：只能跑 kit task show|list|say|act{nl}");
                return Some(rc.trim().parse().unwrap_or(2));
            }
            // (FSOUT: the far kit's own output)
            match std::env::var("FSOUT") {
                Ok(v) => out(&format!("{v}\n")),
                Err(_) => out(&format!("relayed: {}{nl}", args.last().map_or("", String::as_str))),
            }
            0
        }
        // lib.sh's codex: app-server says kit's hooks are all trusted
        "codex-trusted" => {
            if args.first().map(String::as_str) != Some("app-server") {
                return Some(0);
            }
            for l in std::io::stdin().lock().lines().map_while(Result::ok) {
                if l.contains("\"method\":\"hooks/list\"") {
                    out("{\"id\":2,\"result\":{\"data\":[{\"cwd\":\"/\",\"hooks\":[{\"key\":\"k1\",\"source\":\"user\",\"pluginId\":null,\"command\":\"kit sync --hook\",\"trustStatus\":\"trusted\"},{\"key\":\"k2\",\"source\":\"user\",\"pluginId\":null,\"command\":\"kit handoff-hook\",\"trustStatus\":\"trusted\"},{\"key\":\"k3\",\"source\":\"user\",\"pluginId\":null,\"command\":\"kit codex-guard\",\"trustStatus\":\"trusted\"}]}]}}\n");
                }
            }
            0
        }
        // lib.sh's claude: older than kit's MCP plugin wants (--version), the rest the real one (ARG)
        "claude-old" => {
            if args.first().map(String::as_str) == Some("--version") {
                out("1.0.0 (Claude Code)\n");
                return Some(0);
            }
            std::process::Command::new(arg).args(&args).status().ok().and_then(|s| s.code()).unwrap_or(1)
        }
        // tabs' Claude: its KIT_TAB and every argument a line of ARG/args (no newline at the end, as WriteAllText), exit 7
        "claude-args" => {
            let v: Vec<String> = std::iter::once(std::env::var("KIT_TAB").unwrap_or_default()).chain(args).collect();
            let _ = std::fs::write(Path::new(arg).join("args"), v.join("\n"));
            7
        }
        // tabs' hc: get says the foreground is Windows PowerShell; send keeps its last word in ARG/sent, HC_TERMINAL_ID in ARG/from
        "hc-tabs" => {
            match args.first().map(String::as_str) {
                Some("get") => out(&format!("{{\"foreground\":{{\"name\":\"powershell.exe\"}}}}{nl}")),
                Some("send") => {
                    let _ = std::fs::write(Path::new(arg).join("sent"), args.last().map(String::as_str).unwrap_or(""));
                    let _ = std::fs::write(Path::new(arg).join("from"), std::env::var("HC_TERMINAL_ID").unwrap_or_default());
                }
                _ => {}
            }
            0
        }
        // peer's hc: machine ls prints the file ARG, the rest as hc-none
        "hc-machines" => {
            if args.first().map(String::as_str) != Some("machine") {
                return Some(1);
            }
            out(&std::fs::read_to_string(arg).unwrap_or_default());
            0
        }
        // ask-then's hc: hc doc keeps its stdin in $FH/doc
        "hc-doc" => {
            if args.first().map(String::as_str) == Some("doc") {
                let mut s = Vec::new();
                let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut s);
                let _ = std::fs::write(std::env::var_os("FH").map(PathBuf::from).unwrap_or_default().join("doc"), s);
            }
            0
        }
        _ => return None,
    })
}

/// S with its first " HH:MM " (hours 00-29, minutes 00-59) as " "
fn no_time(s: &str) -> String {
    let b = s.as_bytes();
    let hit = (0..b.len().saturating_sub(6)).find(|&i| {
        b[i] == b' ' && (b'0'..=b'2').contains(&b[i + 1]) && b[i + 2].is_ascii_digit() && b[i + 3] == b':' && (b'0'..=b'5').contains(&b[i + 4]) && b[i + 5].is_ascii_digit() && b[i + 6] == b' '
    });
    match hit {
        Some(i) => format!("{} {}", &s[..i], &s[i + 7..]),
        None => s.to_string(),
    }
}

fn append(f: &Path, s: &str) {
    if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = h.write_all(s.as_bytes());
    }
}

/// PROG on PATH (Windows: PROG.exe, .cmd: what lib.ps1 looked for), the first
pub fn which(prog: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path).find_map(|d| {
        let ext: &[&str] = if cfg!(windows) { &["exe", "cmd"] } else { &[""] };
        ext.iter().map(|e| if e.is_empty() { d.join(prog) } else { d.join(format!("{prog}.{e}")) }).find(|p| p.is_file())
    })
}
