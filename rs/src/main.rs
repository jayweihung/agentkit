//! kit-rs: what unix/kit runs instead of its own bash for a few commands (it checks --commit first): reads, kit task say/act/new/take/set/done, kit task stopcheck, kit pending add/done/notify and kit event.
//! Exit 3: not done here (unix/kit then does it itself).
use kit_rs::Kit;
use std::io::Write;

fn out(b: &[u8]) -> ! {
    let b = &*kit_rs::sh::crlf(false, b);
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(b).and_then(|_| o.flush());
    std::process::exit(0)
}
fn out_code(b: &[u8], c: i32) -> ! {
    let b = &*kit_rs::sh::crlf(false, b);
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(b).and_then(|_| o.flush());
    std::process::exit(c)
}

/// exit C; Windows' own commands (KIT_RS_NOBACK): 3 or 4 (bash's, kit.ps1's) are 1, said already (task_w::fallback)
fn own(c: i32) -> ! {
    let back = std::env::var_os("KIT_RS_NOBACK").is_some_and(|v| !v.is_empty());
    std::process::exit(if back && (c == 3 || c == 4) { 1 } else { c })
}

fn main() {
    let raw: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_encoded_bytes()).collect();
    // Windows: kit sync (but --hook with nothing due), init, add, rm, self-update are kit-rs.exe's alone (#291): what it would give
    // back to kit.ps1 (3) or have kit.ps1 do again (4) is said and stops it (1), its parts the same (task_w::fallback)
    if cfg!(windows) && raw.first().is_some_and(|x| matches!(x.as_slice(), b"sync" | b"init" | b"add" | b"rm" | b"remove" | b"self-update")) {
        std::env::set_var("KIT_RS_NOBACK", "1");
    }
    // (kit status's, kit office patrol's own forms of task list: below)
    let special = matches!(raw.iter().map(|x| x.as_slice()).collect::<Vec<_>>().as_slice(), [b"task", b"list", b"--patrol" | b"--autodone" | b"--status"] | [b"task", b"list", b"--status", b"--lite"]);
    if !raw.is_empty() && raw[0] == b"task" && !special && !(raw.len() >= 2 && matches!(raw[1].as_slice(), b"stopcheck" | b"sendcheck" | b"check-commit")) {
        std::process::exit(kit_rs::task_w::main(&raw[1..])); // its words straight out; 3: not done (unix/kit does it)
    }
    if raw.len() >= 2 && raw[0] == b"task" && raw[1] == b"sendcheck" {
        std::process::exit(kit_rs::hook::sendcheck_main(&raw[2..])); // the PreToolUse hook, each Bash command (hook.rs)
    }
    if raw.len() >= 2 && raw[0] == b"task" && raw[1] == b"check-commit" {
        std::process::exit(kit_rs::hook::check_commit_main(&raw[2..])); // git's commit-msg hook (the cards on another machine: asked there)
    }
    if raw.len() >= 2 && raw[0] == b"task" && raw[1] == b"stopcheck" {
        std::process::exit(kit_rs::stop::main(&raw[2..])); // all of it, the Stop hook's side actions too (stop.rs)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"patrol" {
        std::process::exit(kit_rs::task_w::patrol::patrol_main(&raw[2..])); // all of kit office patrol, handed over first (its bash went)
    }
    if raw.len() >= 2 && raw[0] == b"office" && matches!(raw[1].as_slice(), b"say" | b"report" | b"metrics") {
        std::process::exit(kit_rs::task_w::office_w::main(&raw[1], &raw[2..])); // writes (and the morning report, the numbers): its words straight out; 3: bash's
    }
    if raw.len() >= 2 && raw[0] == b"channel" && matches!(raw[1].as_slice(), b"set" | b"join" | b"leave" | b"say") {
        std::process::exit(kit_rs::task_w::chan::chan_main(&raw[1], &raw[2..])); // writes: their words straight out; 3: bash's
    }
    if raw.len() >= 2 && raw[0] == b"channel" && raw[1] == b"reply" {
        std::process::exit(kit_rs::task_w::chan::reply_main(&raw[2..])); // a write: its words straight out; 3: bash's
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
    if raw.len() >= 2 && raw[0] == b"pending" && matches!(raw[1].as_slice(), b"answer" | b"undo" | b"sign-message") {
        std::process::exit(kit_rs::pend_ans::main(&raw[1], &raw[2..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"done" {
        std::process::exit(kit_rs::task_w::pending_main(&raw[2..]));
    }
    if raw.is_empty() || matches!(raw[0].as_slice(), b"compact" | b"ci-template" | b"usage" | b"decisions" | b"place" | b"api" | b"version" | b"--version" | b"help" | b"-h" | b"--help") {
        std::process::exit(kit_rs::rest::main(&raw)); // its words and errors straight out (unix/kit's top, rs_own); 3: bash's (api, version, help, no word: kit.cmd's)
    }
    if raw.len() == 1 && raw[0] == b"claude-settings" {
        std::process::exit(kit_rs::claude::settings_main()); // kit sync's ~/.claude/settings.json (claude.rs), for unix/kit's apply_claude
    }
    if raw.len() == 3 && raw[0] == b"sync-skills" {
        std::process::exit(kit_rs::sync_skills::main(&raw[1..])); // kit sync's skills (sync_skills.rs), for unix/kit's sync_skills
    }
    if raw.len() == 3 && raw[0] == b"sync-mcp-json" {
        std::process::exit(kit_rs::sync_mcp::main(&raw[1..])); // kit sync's MCP in a tool's JSON (sync_mcp.rs), for unix/kit's sync_mcp_json
    }
    if raw.len() == 1 && raw[0] == b"sync-codex" {
        std::process::exit(kit_rs::sync_codex::main()); // kit sync's Codex config.toml (sync_codex.rs), for unix/kit's apply_claude
    }
    if raw.len() == 1 && raw[0] == b"sync-hooks" {
        std::process::exit(kit_rs::sync_hooks::main()); // kit sync's hooks for Codex and omp, omp's compact (sync_hooks.rs), for unix/kit's apply_claude
    }
    if raw.len() == 1 && raw[0] == b"sync-plugins" {
        std::process::exit(kit_rs::sync_plugins::main()); // kit sync's plugins (sync_plugins.rs), for unix/kit's sync_plugins
    }
    if raw.len() == 1 && raw[0] == b"block-plan" {
        std::process::exit(kit_rs::sync_blocks::plan_main()); // kit sync's block_plan (sync_blocks.rs): its rows
    }
    if raw.len() == 1 && raw[0] == b"sync-blocks" {
        std::process::exit(kit_rs::sync_blocks::sync_main()); // kit sync's sync_blocks (sync_blocks.rs), KIT_PLAN: the rows
    }
    if raw.len() == 1 && raw[0] == b"sync-claude-mcp" {
        std::process::exit(kit_rs::sync_cmcp::main()); // kit sync's MCP for Claude: kit's plugin or ~/.claude.json (sync_cmcp.rs), for unix/kit's apply_claude
    }
    if raw.len() == 2 && raw[0] == b"sync-dir" {
        std::process::exit(kit_rs::sync_dirs::dir_main(&raw[1..])); // kit sync's folder with its own (sync_dirs.rs), for unix/kit's apply_dirs
    }
    if raw.len() == 1 && raw[0] == b"ver-record" {
        std::process::exit(kit_rs::sync_ver::main()); // kit sync's version record in state.tsv (sync_ver.rs), for unix/kit's ver_record
    }
    if raw.len() == 1 && raw[0] == b"sync-want" {
        std::process::exit(kit_rs::sync::want_main()); // kit sync's wanted (items.rs), for unix/kit's wanted
    }
    if raw.len() == 1 && raw[0] == b"sync-compact" {
        std::process::exit(kit_rs::sync::compact_main()); // kit sync's team_compact, for unix/kit's team_compact
    }
    if raw.len() == 1 && raw[0] == b"sync-tail" {
        std::process::exit(kit_rs::sync_tail::main()); // kit sync's end: commit hooks, what is new, seen, version_nag (sync_tail.rs), for unix/kit's cmd_sync
    }
    if !raw.is_empty() && raw[0] == b"sync-plan" {
        std::process::exit(kit_rs::sync_plan::main(&raw[1..])); // kit sync --dry-run's words, --expect's hash (sync_plan.rs), for unix/kit's cmd_sync
    }
    if !raw.is_empty() && raw[0] == b"init" {
        own(kit_rs::addrm::init_main(&raw[1..])); // handed over at the top of unix/kit (addrm.rs); 3, 4: bash's
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"add" | b"rm" | b"remove") {
        own(kit_rs::addrm::add_rm_main(&raw[0], &raw[1..])); // the same (addrm.rs), then tell_after; 3, 4: bash's
    }
    #[cfg(unix)]
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"run" | b"open") {
        std::process::exit(kit_rs::run::main(&raw[0], &raw[1..])); // exec'd at the top of unix/kit (run.rs): the tool in this process; bash's: exec'd back
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"export-self" {
        std::process::exit(kit_rs::export_self::main(&raw[1..])); // handed over at the top of unix/kit (export_self.rs); 3: bash's
    }
    #[cfg(windows)]
    if !raw.is_empty() && raw[0] == b"approve" {
        // (kit.ps1 has no kit approve: it signs on the machine that keeps the approvals, never Windows; its words)
        kit_rs::sh::put(true, "kit: 沒有這個指令：approve（打 kit help）\n".as_bytes());
        std::process::exit(1)
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"approve" {
        std::process::exit(kit_rs::approve::main(&raw[1..])); // handed over at the top of unix/kit (approve.rs); 3: bash's
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"uninstall" {
        std::process::exit(kit_rs::uninstall::main(&raw[1..])); // handed over at the top of unix/kit (uninstall.rs); 3: bash's
    }
    if !raw.is_empty() && raw[0] == b"self-update" {
        own(kit_rs::self_up::main()); // handed over at the top of unix/kit (self_up.rs); 5: unix/kit ends 1; 3: bash's
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"install-tool" {
        std::process::exit(kit_rs::tool::main(&raw[1..])); // handed over at the top of unix/kit (tool.rs); 3: bash's
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"install-deps" {
        std::process::exit(kit_rs::deps::main(&raw[1..])); // handed over at the top of unix/kit (deps.rs); 4, 6: unix/kit does kit sync's part after it; 3: bash's
    }
    if raw.len() == 1 && raw[0] == b"sync-fetch" {
        std::process::exit(kit_rs::sync_src::fetch_main()); // kit sync's sources: fetched, then add_includes (sync_src.rs), for unix/kit's rs_fetch
    }
    if raw.len() == 1 && raw[0] == b"sync-rules" {
        std::process::exit(kit_rs::sync_files::rules_main()); // kit sync's CLAUDE.md, Codex's and omp's AGENTS.md (sync_files.rs), for unix/kit's apply_rules
    }
    if raw.len() == 5 && raw[0] == b"mcp-paste" {
        // mcp.rs's paste: unix/mcp.awk -v mode=FORM -v name=NAME -v pin=PIN FILE's lines, for the tests (tests/sh/rs-win.sh)
        let i = std::fs::read(String::from_utf8_lossy(&raw[4]).as_ref()).unwrap_or_default();
        let o = kit_rs::mcp::paste(&String::from_utf8_lossy(&raw[1]), &i, &raw[2], &raw[3]);
        let mut so = std::io::stdout().lock();
        let _ = so.write_all(&o).and_then(|_| so.flush());
        std::process::exit(0);
    }
    if !raw.is_empty() && raw[0] == b"json-awk" {
        std::process::exit(kit_rs::json::main(&raw[1..])); // unix/json.awk's reading, printing and ops (json.rs), for the tests and kit-rs itself
    }
    if !raw.is_empty() && raw[0] == b"sync" {
        if raw.get(1).is_none_or(|x| x != b"--hook") {
            own(kit_rs::sync_run::main(&raw[1..])); // kit sync, handed over at the top of unix/kit (sync_run.rs); 3, 4: bash's
        }
        own(kit_rs::sync::hook_main(&raw[1..])); // kit sync --hook (sync.rs): a sync due started in the background; Windows: kit.ps1's
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"diff" | b"update") {
        std::process::exit(kit_rs::diff_up::main(&raw[0], &raw[1..])); // kit diff, kit update, a write (diff_up.rs); 3: bash's
    }
    if !raw.is_empty() && raw[0] == b"collect" {
        std::process::exit(kit_rs::collect::main(&raw[1..])); // kit collect, a write (collect.rs); 3: bash's
    }
    if !raw.is_empty() && raw[0] == b"push" {
        std::process::exit(kit_rs::push::main(&raw[1..])); // kit push --status (push.rs); 3: the rest of kit push is bash's
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"list" | b"ls") {
        std::process::exit(if raw.len() == 1 { kit_rs::list::text_main() } else { kit_rs::list::main(&raw[1..]) }); // kit list (text); --json: the cached one (list.rs); 3: bash works it out
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"check" | b"check-dirs") {
        std::process::exit(if raw[0] == b"check" { kit_rs::check::main(&raw[1..]) } else { kit_rs::check::dirs_main(&raw[1..]) }); // kit check, check_dirs (check.rs)
    }
    if !raw.is_empty() && raw[0] == b"tab" && raw.get(1).is_none_or(|x| x != b"list") {
        let (sub, rest): (&[u8], &[Vec<u8>]) = if raw.len() >= 2 { (&raw[1], &raw[2..]) } else { (b"", &[]) };
        std::process::exit(match sub {
            b"bind" => kit_rs::agents::tab_bind_main(rest),
            b"resume" => kit_rs::agents::tab_resume_main(rest),
            _ => kit_rs::agents::tab_main(sub, rest),
        }); // kit tab show, rm, keep, bind, resume (agents.rs); 3: bash's
    }
    if !raw.is_empty() && raw[0] == b"agents" {
        std::process::exit(kit_rs::agents::agents_main(&raw[1..])); // kit agents --json (agents.rs); 3: --open, bash's
    }
    if !raw.is_empty() && raw[0] == b"agent" {
        std::process::exit(kit_rs::agents::agent_main(&raw[1..])); // kit agent NAME add|rm|delete, a write (agents.rs); 3: bash's
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"describe" | b"new" | b"tools" | b"outdated") {
        std::process::exit(kit_rs::gen::main(&raw)); // kit describe, new, tools, outdated (gen.rs); 3: bash's
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"files" | b"used") {
        std::process::exit(if raw[0] == b"files" { kit_rs::files::files_main(&raw[1..]) } else { kit_rs::files::used_main(&raw[1..]) }); // (files.rs); 3 (unix): omp, bash's (Windows: all of it here)
    }
    // Claude's status line and hooks (hooks.rs): what they hand over on stdin, their words straight out
    match raw.first().map(|x| x.as_slice()) {
        Some(b"statusline") => std::process::exit(kit_rs::hooks::statusline_main()),
        Some(b"subagent-hook") => std::process::exit(kit_rs::hooks::subagent_main()),
        Some(b"handoff-hook") => std::process::exit(kit_rs::hooks::handoff_main()),
        Some(b"codex-guard") => std::process::exit(kit_rs::hooks::codex_guard_main()), // Codex's PreToolUse hook; 3: no ctx/required-deny.txt
        Some(b"hold") => std::process::exit(kit_rs::hold::main(&raw[1..])), // state.tsv's held (hold.rs); 3: bash says why
        Some(b"context") => std::process::exit(kit_rs::hooks::context_main(&raw[1..])), // the Kit panel's, each agent; 3 (unix): --detail, another user's agent, a Claude found another way (Windows: all of it here, ctx_detail.rs)
        Some(b"note") => std::process::exit(kit_rs::note::main(&raw[1..])), // kit note (note.rs); 3: the cards elsewhere, bash's errors (Windows: said here)
        Some(b"status") => std::process::exit(kit_rs::status::main(&raw[1..])), // kit status --json (status.rs)
        _ => {}
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    // kit office mine, kit channel list|show: on the cards' machine (cmd_office's, cmd_channel's far part), its words printed here
    if matches!(a.as_slice(), ["office", "mine", ..] | ["channel", "list" | "show", ..]) && !a.contains(&"--status") && std::env::var_os("KIT_TASKS_HERE").map_or(true, |v| v.is_empty()) {
        let sh = kit_rs::sh::Sh::new(Kit::from_env().conf);
        if !sh.office_get("tasks").is_empty() {
            let json = a.iter().take_while(|x| **x != "--").any(|x| *x == "--json");
            let args: Vec<Vec<u8>> = a.iter().map(|x| x.as_bytes().to_vec()).collect();
            std::process::exit(kit_rs::task_w::far::far_kit(&sh, &args, json));
        }
    }
    // the cards on another machine (office.conf tasks=, TASK_ON; KIT_TASKS_HERE: asked from there): bash forwards it (unix/kit
    // hands these over before it looks, #291; task list --status, pending --lines: kit status's parts, this machine's own)
    let read = matches!(a.as_slice(), ["pending"] | ["pending", "--json"]);
    if read && std::env::var_os("KIT_TASKS_HERE").map_or(true, |v| v.is_empty()) {
        let sh = kit_rs::sh::Sh::new(Kit::from_env().conf);
        if !sh.office_get("tasks").is_empty() {
            // pend_far: the questions are with the cards: their list there; the text one: this machine's own after it
            let json = a.len() == 2;
            kit_rs::sh::json_out(json);
            let o = kit_rs::task_w::far::far_pending(&sh, json).unwrap_or_else(|c| std::process::exit(c));
            let mut b = if o.is_empty() { Vec::new() } else { [&o[..], b"\n"].concat() };
            if !json {
                let k = Kit::from_env().pend_prune();
                if !kit_rs::pending::ids(&k.pend_dir()).is_empty() {
                    let h = kit_rs::sh::cmd_out("hostname", &["-s"]).or_else(|| kit_rs::sh::cmd_out("uname", &["-n"])).unwrap_or_default();
                    b.extend_from_slice(&["【這台（".as_bytes(), &h, "）的】\n".as_bytes()].concat());
                    b.extend_from_slice(&k.pending_text());
                }
            }
            out(&b)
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
            let p = kit_rs::card::Patrol { idle: sec("TASK_IDLE", 7200.0), actidle: sec("TASK_ACTIDLE", 1800.0), evs: env("TASK_EVS").into_bytes(), down, stall: Vec::new(), mine: !env("TASK_MINE").is_empty() };
            out(&Kit::from_env().task_patrol(&p))
        }
        ["channel", "show", rest @ ..] => std::process::exit(kit_rs::office::show_main(rest)),
        ["channel", "list", rest @ ..] => std::process::exit(kit_rs::office::channel_main(rest)),
        ["channel", rest @ ..] => std::process::exit(kit_rs::office::cstop(rest, kit_rs::task_w::chan::CUSE)), // (no such word)
        ["office", "scan", w] => out(&kit_rs::office::scan(w).unwrap_or_else(|| std::process::exit(kit_rs::task_w::fallback("office-usage")))),
        ["tab", "list", rest @ ..] => std::process::exit(kit_rs::tabs::list_main(rest)),
        ["office", "hc-ls"] => out(&kit_rs::office::hc_ls()), // (kit office patrol's start_stuck, start_limit: rs_part)
        ["office", "split-due"] => out(&kit_rs::office::split_due_scan()), // (kit office patrol's split_due late, rs_part)
        ["office", "hc-status", rest @ ..] => out(&kit_rs::office::hc_status(rest)), // (held_nudge's, rs_part)
        ["office", "tab-state", rest @ ..] => out(&kit_rs::office::tab_states(rest)), // (kit office patrol's, rs_part: all at once)
        ["office", "mine", rest @ ..] => std::process::exit(kit_rs::office::mine_main(rest)),
        ["office", ..] => std::process::exit(kit_rs::rest::main(&raw)), // (no word, or one it does not take: its usage; say, report, metrics: 3)
        ["task", "list", "--autodone"] => out(&Kit::from_env().task_autodone()),
        ["task", "list", "--status"] => out(&Kit::from_env().task_status(false)),
        ["task", "list", "--status", "--lite"] => out(&Kit::from_env().task_status(true)),
        ["pending", "--lines"] => out(&Kit::from_env().pending_lines()),
        ["pending", "--json"] => {
            kit_rs::sh::json_out(true);
            out(&Kit::from_env().pend_prune().pending_json())
        }
        ["pending"] | ["pending", "list", ..] => out(&Kit::from_env().pend_prune().pending_text()),
        ["pending", ..] => {
            // a word kit pending does not take: its usage (--json: on stdout too, as JSON)
            let m = include_str!("pending_use.txt");
            eprintln!("kit: {m}");
            if a.get(1) == Some(&"--json") {
                let j = |x: &str| String::from_utf8_lossy(&kit_rs::sh::json_s(x.as_bytes())).into_owned();
                out_code(format!("{{\"error\": {{\"code\": \"usage\", \"message\": {}}}}}\n", j(m)).as_bytes(), 1)
            }
            std::process::exit(1)
        }
        _ => std::process::exit(kit_rs::rest::main(&raw)), // a command kit has, not done here: 3 (nothing unix/kit hands over); else 沒有這個指令
    }
}
