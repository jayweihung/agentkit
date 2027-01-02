//! kit-rs: all of kit (~/.local/bin/kit links to it; Windows: kit.cmd runs it). There is no launcher in front of it any more:
//! what is not taken is said, exit 1.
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

/// exit C; 3 or 4: a part of it crashed or could not write (what it wrote first put back where it can be): said, 1
fn own(c: i32) -> ! {
    if c == 3 || c == 4 {
        kit_rs::sh::put(true, format!("kit: kit {} 沒做完：有一步當掉或寫不進檔案（上面有說的照著看），再跑一次；還是不行就 kit self-update\n", std::env::args().nth(1).unwrap_or_default()).as_bytes());
    }
    std::process::exit(if c == 3 || c == 4 { 1 } else { c })
}

fn main() {
    let raw: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_encoded_bytes()).collect();
    // run by another machine (HC_PEER, #297): its env and words checked before anything reads them
    if let Err(e) = kit_rs::peer::guard(&raw) {
        kit_rs::sh::put(true, format!("kit: {e}\n").as_bytes());
        std::process::exit(1);
    }
    // (#601) the Claude login token kit open gives a Claude cell: never in what kit runs (hc, ssh, git, kit open's other tools)
    kit_rs::claude_pipe::take();
    #[cfg(windows)]
    kit_rs::os::keep_std();
    // the kit process an agent ran (hooks.rs kit_pid): this one; a kit-rs this one runs directly (current_exe) keeps it
    #[cfg(unix)]
    if std::env::var_os("KIT_RS_PID").is_none_or(|v| v.is_empty()) {
        std::env::set_var("KIT_RS_PID", std::process::id().to_string());
    }
    // ssh without a login shell (CI's kit sync) has no ~/.local/bin on PATH: hc (and kit) live there
    #[cfg(unix)]
    {
        let b = std::path::Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".local/bin");
        let p = std::env::var_os("PATH").unwrap_or_default();
        if !std::env::split_paths(&p).any(|d| d == b) {
            if let Ok(n) = std::env::join_paths(std::iter::once(b).chain(std::env::split_paths(&p))) {
                std::env::set_var("PATH", n);
            }
        }
    }
    // KIT_OFF=1: a test that must not reach the real kit, whatever PATH it ends up with (#150: a setup test ran app-ci, which
    // puts ~/.local/bin first, and opened actions on real cards). Nothing is read or written. Not as a hook (`--hook`,
    // `*-hook`, Codex's `codex-guard`): Claude only blocks on exit 2, so KIT_OFF=1 in an agent's own environment would turn kit's guards off
    let hook = raw.iter().any(|a| a == b"--hook") || raw.first().is_some_and(|a| a.ends_with(b"-hook") || a == b"codex-guard");
    if !hook && std::env::var_os("KIT_OFF").is_some_and(|v| v == "1") {
        eprintln!("kit：KIT_OFF=1（在測試裡），沒有做");
        std::process::exit(1);
    }
    // (kit status's, kit office patrol's own forms of task list: below)
    let special = matches!(raw.iter().map(|x| x.as_slice()).collect::<Vec<_>>().as_slice(), [b"task", b"list", b"--patrol" | b"--autodone" | b"--status"] | [b"task", b"list", b"--status", b"--lite"]);
    if raw.len() >= 2 && raw[0] == b"task" && raw[1] == b"talk" {
        std::process::exit(kit_rs::task_w::tell::main(&raw[2..])); // kit talk tell's, reply's record, where the cards are (#1303)
    }
    if !raw.is_empty() && raw[0] == b"task" && !special && !(raw.len() >= 2 && matches!(raw[1].as_slice(), b"stopcheck" | b"sendcheck" | b"check-commit")) {
        std::process::exit(kit_rs::task_w::main(&raw[1..])); // its words straight out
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
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"due" {
        std::process::exit(kit_rs::task_w::patrol::due_main(&raw[2..])); // (#633) a time come, at once (patrol.rs; not on peer.rs's list)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"relaunch-run" {
        std::process::exit(kit_rs::relaunch::run_main(&raw[2..])); // the patrol's own restart of one tab here (relaunch.rs; not on peer.rs's list)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"fence-knock" {
        std::process::exit(kit_rs::fence::knock_main(&raw[2..])); // (fence.rs's proof, in the sandbox; not on peer.rs's list)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"review-void" {
        std::process::exit(kit_rs::gpt_review::void_main(&raw[2..])); // (#1508; not on peer.rs's list)
    }
    if !raw.is_empty() && raw[0] == b"pr" {
        std::process::exit(kit_rs::pr::main(&raw[1..])); // (#1532) a cell's branch and PR, by its role
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"pr-run" {
        std::process::exit(kit_rs::pr::run_main(&raw[2..])); // what kit pr left, sent (the patrol's, in the background)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"swap-run" {
        std::process::exit(kit_rs::swap::run_main(&raw[2..])); // the patrol's own swap of one tab here (swap.rs; not on peer.rs's list)
    }
    if raw.len() >= 2 && raw[0] == b"office" && raw[1] == b"all" {
        std::process::exit(kit_rs::task_w::all::main(&raw[2..])); // (#962) one sentence to every cell
    }
    if raw.len() >= 2 && raw[0] == b"office" && matches!(raw[1].as_slice(), b"say" | b"report" | b"metrics") {
        std::process::exit(kit_rs::task_w::office_w::main(&raw[1], &raw[2..])); // writes (and the morning report, the numbers): its words straight out
    }
    if raw.len() >= 2 && raw[0] == b"channel" && matches!(raw[1].as_slice(), b"set" | b"join" | b"leave" | b"say" | b"order") {
        std::process::exit(kit_rs::task_w::chan::chan_main(&raw[1], &raw[2..])); // writes: their words straight out
    }
    if raw.len() >= 2 && raw[0] == b"channel" && raw[1] == b"reply" {
        std::process::exit(kit_rs::task_w::chan::reply_main(&raw[2..])); // a write: its words straight out
    }
    if !raw.is_empty() && raw[0] == b"mods" {
        std::process::exit(kit_rs::task_w::mods::main(&raw[1..])); // which mods each computer's Herdr window loaded (#1094)
    }
    if !raw.is_empty() && raw[0] == b"talk" {
        std::process::exit(kit_rs::task_w::talk::main(&raw[1..])); // what the assistant in Herdr is shown, the task its owner pressed for (#1278)
    }
    if !raw.is_empty() && raw[0] == b"event" {
        std::process::exit(kit_rs::task_w::event_main(&raw[1..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"add" {
        std::process::exit(kit_rs::task_w::add_main(&raw[2..]));
    }
    if raw.len() >= 2 && raw[0] == b"pending" && raw[1] == b"recheck" {
        std::process::exit(kit_rs::task_w::recheck_main(&raw[2..]));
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
        std::process::exit(kit_rs::rest::main(&raw)); // its words and errors straight out
    }
    if !raw.is_empty() && raw[0] == b"mcp-gate" {
        std::process::exit(kit_rs::mcp_gate::main(&raw[1..])); // (#1508) a GPT cell's way to the MCP servers of a role with limits
    }
    if !raw.is_empty() && raw[0] == b"mcp-out" {
        std::process::exit(kit_rs::mcp_out::main(&raw[1..])); // (#1536) what a cell's sandbox does not let it do, as tools with fixed words
    }
    if raw.len() == 1 && raw[0] == b"mcp-task" {
        std::process::exit(kit_rs::mcp_task::main()); // (#570) the kit-task MCP: reply on a card that asked this cell, show a card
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
        own(kit_rs::addrm::init_main(&raw[1..])); // addrm.rs
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"add" | b"rm" | b"remove") {
        own(kit_rs::addrm::add_rm_main(&raw[0], &raw[1..])); // the same (addrm.rs), then tell_after
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"run" | b"open") {
        std::process::exit(kit_rs::run::main(&raw[0], &raw[1..])); // exec'd at the top of unix/kit (run.rs): the tool in this process
    }
    if !raw.is_empty() && raw[0] == b"claude-token" {
        std::process::exit(kit_rs::claude_token::main(&raw[1..])); // (#601) claude_token.rs
    }
    if !raw.is_empty() && raw[0] == b"rootd" {
        std::process::exit(kit_rs::rootd::main(&raw[1..])); // (#781) rootd.rs: the Mac's root service
    }
    if !raw.is_empty() && raw[0] == b"link" {
        std::process::exit(kit_rs::link::main(&raw[1..])); // (#679) link.rs
    }
    if !raw.is_empty() && raw[0] == b"export-self" {
        std::process::exit(kit_rs::export_self::main(&raw[1..])); // export_self.rs
    }
    #[cfg(windows)]
    if !raw.is_empty() && raw[0] == b"approve" {
        // (kit.ps1 has no kit approve: it signs on the machine that keeps the approvals, never Windows; its words)
        kit_rs::sh::put(true, "kit: 沒有這個指令：approve（打 kit help）\n".as_bytes());
        std::process::exit(1)
    }
    #[cfg(unix)]
    if !raw.is_empty() && raw[0] == b"approve" {
        std::process::exit(kit_rs::approve::main(&raw[1..])); // approve.rs
    }
    if !raw.is_empty() && raw[0] == b"uninstall" {
        std::process::exit(kit_rs::uninstall::main(&raw[1..])); // uninstall.rs
    }
    if !raw.is_empty() && raw[0] == b"self-update" {
        // (#693: --help was not read, and it updated)
        if raw.len() > 1 {
            let help = matches!(raw[1].as_slice(), b"--help" | b"-h");
            kit_rs::sh::put(!help, "用法：kit self-update（把 kit 更新到核准過的最新版；沒有別的選項）\n".as_bytes());
            std::process::exit(!help as i32);
        }
        std::process::exit(kit_rs::self_up::main()); // self_up.rs
    }
    if !raw.is_empty() && raw[0] == b"install-tool" {
        std::process::exit(kit_rs::tool::main(&raw[1..])); // tool.rs
    }
    if !raw.is_empty() && raw[0] == b"install-deps" {
        own(kit_rs::deps::main(&raw[1..])); // deps.rs, then kit sync's part
    }
    if raw.len() == 1 && raw[0] == b"sync-fetch" {
        std::process::exit(kit_rs::sync_src::fetch_main()); // kit sync's sources: fetched, then add_includes (sync_src.rs), for unix/kit's rs_fetch
    }
    if raw.len() == 1 && raw[0] == b"sync-rules" {
        std::process::exit(kit_rs::sync_files::rules_main()); // kit sync's CLAUDE.md, Codex's and omp's AGENTS.md (sync_files.rs), for unix/kit's apply_rules
    }
    if !raw.is_empty() && raw[0] == b"json-awk" {
        std::process::exit(kit_rs::json::main(&raw[1..])); // json.rs's reading, printing and ops (once unix/json.awk's), for the tests
    }
    if !raw.is_empty() && raw[0] == b"sync" {
        if raw.get(1).is_none_or(|x| x != b"--hook") {
            own(kit_rs::sync_run::main(&raw[1..])); // kit sync (sync_run.rs)
        }
        own(kit_rs::sync::hook_main()); // kit sync --hook (sync.rs): a sync due started in the background
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"diff" | b"update") {
        std::process::exit(kit_rs::diff_up::main(&raw[0], &raw[1..])); // kit diff, kit update, a write (diff_up.rs)
    }
    if !raw.is_empty() && raw[0] == b"collect" {
        std::process::exit(kit_rs::collect::main(&raw[1..])); // kit collect, a write (collect.rs)
    }
    if !raw.is_empty() && raw[0] == b"push" {
        std::process::exit(kit_rs::push::main(&raw[1..])); // kit push (push.rs, push_send.rs)
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"list" | b"ls") {
        std::process::exit(if raw.len() == 1 { kit_rs::list::text_main() } else { kit_rs::list::main(&raw[1..]) }); // kit list (text); --json (list.rs)
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"check" | b"check-dirs") {
        std::process::exit(if raw[0] == b"check" { kit_rs::check::main(&raw[1..]) } else { kit_rs::check::dirs_main(&raw[1..]) }); // kit check, check_dirs (check.rs)
    }
    if !raw.is_empty() && raw[0] == b"tab" && raw.get(1).is_none_or(|x| x != b"list") {
        let (sub, rest): (&[u8], &[Vec<u8>]) = if raw.len() >= 2 { (&raw[1], &raw[2..]) } else { (b"", &[]) };
        std::process::exit(match sub {
            b"bind" => kit_rs::agents::tab_bind_main(rest),
            b"resume" => kit_rs::agents::tab_resume_main(rest),
            b"use" => kit_rs::swap::use_main(rest), // (#1362) the cell goes on with the other company's agent
            b"claude" => kit_rs::claude_token::tab_main(rest), // (#601) the tab's Claude account and model
            b"relaunch" => kit_rs::relaunch::tab_main(rest), // (#492) a tab restarted, --now: not waiting for its subagents or for jay to leave it
            b"wake" => kit_rs::wake::tab_main(rest), // (#1186) a new conversation there, given its role's wake: line
            b"pics" => kit_rs::pics::tab_main(rest), // (#1215) the pictures of its conversation, whole
            _ => kit_rs::agents::tab_main(sub, rest),
        }); // kit tab show, rm, keep, bind, resume (agents.rs)
    }
    if !raw.is_empty() && raw[0] == b"agents" {
        std::process::exit(kit_rs::agents::agents_main(&raw[1..])); // kit agents --json (agents.rs)
    }
    if !raw.is_empty() && raw[0] == b"agent" {
        std::process::exit(kit_rs::agents::agent_main(&raw[1..])); // kit agent NAME add|rm|delete, a write (agents.rs)
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"describe" | b"new" | b"tools" | b"outdated") {
        std::process::exit(kit_rs::gen::main(&raw)); // kit describe, new, tools, outdated (gen.rs)
    }
    if !raw.is_empty() && raw[0] == b"show" {
        std::process::exit(kit_rs::show::main(&raw[1..])); // kit show mcp NAME (show.rs)
    }
    if !raw.is_empty() && matches!(raw[0].as_slice(), b"files" | b"used") {
        std::process::exit(if raw[0] == b"files" { kit_rs::files::files_main(&raw[1..]) } else { kit_rs::files::used_main(&raw[1..]) }); // (files.rs)
    }
    // Claude's status line and hooks (hooks.rs): what they hand over on stdin, their words straight out
    match raw.first().map(|x| x.as_slice()) {
        Some(b"statusline") => std::process::exit(kit_rs::hooks::statusline_main()),
        Some(b"subagent-hook") => std::process::exit(kit_rs::hooks::subagent_main()),
        Some(b"compact-hook") => std::process::exit(kit_rs::sync::compact_hook_main()), // Claude's PreCompact (#1432)
        Some(b"handoff-hook") => std::process::exit(kit_rs::hooks::handoff_main()),
        Some(b"codex-guard") => std::process::exit(kit_rs::hooks::codex_guard_main()), // Codex's PreToolUse hook
        Some(b"web-first-hook") => std::process::exit(kit_rs::webfetch::first_main()), // WebFetch before web_page (webfetch.rs)
        Some(b"mcp-only-hook") => std::process::exit(kit_rs::run::mcp_only_main(&raw[1..])), // a role's MCP tools by its tools.only (run.rs)
        Some(b"source-miss") => std::process::exit(kit_rs::miss::main(&raw[1..])), // (miss.rs starts it, detached)
        Some(b"hold") => std::process::exit(kit_rs::hold::main(&raw[1..])), // state.tsv's held (hold.rs)
        Some(b"context") => std::process::exit(kit_rs::hooks::context_main(&raw[1..])), // the Kit panel's, each agent (ctx_detail.rs)
        Some(b"note") => std::process::exit(kit_rs::note::main(&raw[1..])), // kit note (note.rs); 3: Windows only, the cards elsewhere
        Some(b"status") => std::process::exit(kit_rs::status::main(&raw[1..])), // kit status --json (status.rs)
        _ => {}
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    if matches!(a.as_slice(), ["pending", "list", ..]) {
        // (#1097: --json printed the text one; #693: this machine's only, "nothing waits" with the questions on the cards'
        // machine, and any word after it taken) list is kit pending itself
        a.remove(1);
    }
    // (#693: typed some 20 times a day) kit pending show ID: that one of kit pending
    let one = match a.as_slice() {
        ["pending", "show", id] if !id.starts_with('-') => Some(*id),
        _ => None,
    };
    if one.is_some() {
        a.truncate(1);
    }
    let asks = |b: Vec<u8>| match one {
        None => out(&b),
        Some(id) => match kit_rs::pending::only(&b, id) {
            Some(b) => out(&b),
            None => {
                eprintln!("kit: 沒有在等的題「{id}」（一天內答過的在 kit pending --json 的 answered，更早的看 kit decisions）");
                std::process::exit(1)
            }
        },
    };
    // kit office mine, kit channel list|show: on the cards' machine (cmd_office's, cmd_channel's far part), its words printed here
    // (#961) recommend list|take|drop too: the Kit panel's, on the owner's computer the cards are not on
    if matches!(a.as_slice(), ["office", "mine", ..] | ["channel", "list" | "show", ..] | ["recommend", "list" | "take" | "drop", ..]) && !a.contains(&"--status") && std::env::var_os("KIT_TASKS_HERE").map_or(true, |v| v.is_empty()) {
        let sh = kit_rs::sh::Sh::new(Kit::from_env().conf);
        if !sh.office_get("tasks").is_empty() {
            let json = a.iter().take_while(|x| **x != "--").any(|x| *x == "--json");
            let args: Vec<Vec<u8>> = a.iter().map(|x| x.as_bytes().to_vec()).collect();
            std::process::exit(kit_rs::task_w::far::far_kit(&sh, &args, json));
        }
    }
    if a.first() == Some(&"recommend") {
        std::process::exit(kit_rs::recommend::main(&raw[1..])); // kit recommend (recommend.rs, #615)
    }
    // the cards on another machine (office.conf tasks=, TASK_ON; KIT_TASKS_HERE: asked from there): bash forwards it (unix/kit
    // hands these over before it looks, #291; task list --status, pending --lines: kit status's parts, this machine's own)
    let read = matches!(a.as_slice(), ["pending"] | ["pending", "--json"] | ["pending", "--json", "--id", _]);
    if read && std::env::var_os("KIT_TASKS_HERE").map_or(true, |v| v.is_empty()) {
        let sh = kit_rs::sh::Sh::new(Kit::from_env().conf);
        if !sh.office_get("tasks").is_empty() {
            // pend_far: the questions are with the cards: their list there; the text one: this machine's own after it
            let json = a.len() > 1;
            kit_rs::sh::json_out(json);
            let o = kit_rs::task_w::far::far_pending(&sh, json, a.get(3).map(|x| x.as_bytes())).unwrap_or_else(|c| std::process::exit(c));
            let mut b = if o.is_empty() { Vec::new() } else { [&o[..], b"\n"].concat() };
            if !json {
                let k = Kit::from_env().pend_prune();
                if !kit_rs::pending::ids(&k.pend_dir()).is_empty() {
                    let h = kit_rs::sh::cmd_out("hostname", &["-s"]).or_else(|| kit_rs::sh::cmd_out("uname", &["-n"])).unwrap_or_default();
                    b.extend_from_slice(&["【這台（".as_bytes(), &h, "）的】\n".as_bytes()].concat());
                    b.extend_from_slice(&k.pending_text());
                }
            }
            asks(b)
        }
    }
    match a.as_slice() {
        // LF on Windows too, not out()'s CR LF: the kit-rs.exe installed asks the new one this before it puts it in, and those of
        // a6030b8 and 55b1f57 take only the LF off (the CR left: never the commit, no self-update on Windows)
        ["--commit"] => {
            let _ = std::io::stdout().write_all(concat!(env!("KIT_COMMIT"), "\n").as_bytes());
            std::process::exit(0)
        }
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
        ["office", "scan", w] => out(&kit_rs::office::scan(w).unwrap_or_else(|| std::process::exit(kit_rs::task_w::refuse("usage", format!("kit office scan 沒有 {w} 這一種（kit 自己用的，只有 done、event、take）").as_bytes())))),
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
        ["pending", "--json"] | ["pending", "--json", "--id", _] => {
            kit_rs::sh::json_out(true);
            out(&Kit::from_env().pend_prune().pending_json(a.get(3).map(|x| x.as_bytes())))
        }
        ["pending"] => asks(Kit::from_env().pend_prune().pending_text()),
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
        _ => std::process::exit(kit_rs::rest::main(&raw)), // 沒有這個指令
    }
}
