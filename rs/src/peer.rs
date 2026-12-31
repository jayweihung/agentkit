//! HC_PEER (#297): another machine ran this kit through its core (hc exec). core sets HC_PEER=<that machine>, which the caller
//! cannot, and passes on only the env names its [peers.X] env lists. Before anything here reads them: kit's other KIT_* out, the
//! caller is one of that machine's tabs (KIT_TAB <peer>/…), only what a far call or home's CI asks is taken (a list, not the
//! flags refused alone: one flag missed would be a way in), and no flag runs a command, opens or reads a file of this machine.
//! (Its answers count as the terminal's: pend_ans.rs pend_from.)

/// the KIT_* a far call sends (task_w/far.rs), and Windows kit.cmd's KIT_RS_PS1 (set by kit.cmd here after anything sent: where
/// kit's lib\ is); every other one is this machine's own business
const KEEP: [&str; 9] = ["KIT_TASKS_HERE", "KIT_SHOT_IN", "KIT_TAB", "KIT_AGENT", "KIT_TAB_TASK", "KIT_REPO", "KIT_PROOF_WEAK", "KIT_EVENT_CELLS", "KIT_RS_PS1"];

/// what another machine's tab may ask of the cards here (#297, t10v's and t1h's list): the first word, the second ("": none, "*":
/// any); the flags checked below, a few forms more after it
const AS_TAB: [(&str, &[&str]); 5] = [
    ("task", &["say", "act", "new", "take", "set", "done", "list", "show", "goal", "shot", "design", "meet", "mine", "page", "stopcheck", "every", "talk"]),
    ("pending", &["", "--json", "list", "add", "done", "answer", "undo", "notify", "sign-message", "recheck"]),
    // (t10v 15:38: join, leave only for KIT_TAB itself; office mine to read, not --clear)
    // (#1045) order: where the panel draws a channel and its cells, nothing else reads it; chan.rs order_cmd checks its names
    ("channel", &["list", "show", "say", "reply", "join", "leave", "order"]),
    ("office", &["say", "mine"]),
    // (review, ask, act: --by says who, and could be anyone)
    ("event", &["ci", "scratch", "pr", "deploy", "on"]),
];
/// asked with no tab, these words exactly (tab show: any after it): home's CI (#297 771's exec list), the patrol's, metrics'
// (t10v 15:1x, draft v4) kit sync bare only: 771 kit-versions calls it; (#659) kit api: the Kit mod's ask of a machine's
// cells (refused, every one there showed "kit 不能用")
const BARE: [&[&str]; 8] = [&["--version"], &["--commit"], &["api"], &["status", "--json"], &["self-update"], &["sync"], &["tab", "list", "--json"], &["office", "metrics", "--raw"]];

/// (#492) the Kit mod's reads of one of this machine's agents (its pane's chips: what it reads, how full, its note): kit list
/// --json, kit context (--detail last, with no Claude Code started to ask it: guard) and kit note --pid --json, each flag at most once,
/// --pid this machine's (hc get of the terminal here gives it), --dir an absolute folder that is there (list keeps no cache
/// for it: list.rs far). They only read and print; refused,
/// every far cell's chip said 出錯了
fn agent_read(args: &[Vec<u8>]) -> bool {
    let w = |i: usize| args.get(i).map_or(&b""[..], |a| a.as_slice());
    let pid_ok = |v: &[u8]| !v.is_empty() && v.len() <= 10 && v.iter().all(u8::is_ascii_digit);
    if args.len() == 4 && w(0) == b"note" && w(1) == b"--pid" && pid_ok(w(2)) && w(3) == b"--json" {
        return true;
    }
    let rest = match (w(0), w(1)) {
        (b"list", b"--json") => &args[2..],
        // (#796) --detail [--fresh] last: the context window's split, asked with KIT_CTX_PROBE=0 (guard), from the transcript
        // only, no Claude Code started here
        (b"context", b"--pid") if pid_ok(w(2)) => {
            let mut e = args.len();
            if e > 3 && w(e - 1) == b"--fresh" && w(e - 2) == b"--detail" {
                e -= 2;
            } else if e > 3 && w(e - 1) == b"--detail" {
                e -= 1;
            }
            &args[3..e]
        }
        _ => return false,
    };
    let mut seen: Vec<&[u8]> = vec![];
    rest.len() % 2 == 0
        && rest.chunks(2).all(|p| {
            let (f, v) = (p[0].as_slice(), p[1].as_slice());
            let ok = match f {
                b"--pid" => w(0) == b"list" && pid_ok(v),
                b"--tool" => crate::llm::Llm::of(v).is_some(),
                // (C:\… on Windows, / elsewhere; no line break)
                // (t10v on bdea87e: a folder that is there, not any path)
                b"--dir" => std::path::Path::new(&*String::from_utf8_lossy(v)).is_dir() && (v.starts_with(b"/") || (v.len() > 2 && v[0].is_ascii_alphabetic() && v[1] == b':' && v[2] == b'\\')) && !v.iter().any(|&c| c == b'\n' || c == b'\r' || c == 0),
                _ => false,
            };
            let first = !seen.contains(&f);
            seen.push(f);
            ok && first
        })
}

/// kit tab use <tab | root/tN> <LLM> [--check | --model M (GPT's)]
fn use_words(a: &[Vec<u8>]) -> bool {
    use crate::llm::Llm;
    let w: Vec<&[u8]> = a.iter().map(|x| x.as_slice()).collect();
    let cell = |t: &[u8]| tab_name_ok(t.strip_prefix(b"root/").unwrap_or(t));
    let word = |m: &[u8]| m.first().is_some_and(u8::is_ascii_alphanumeric) && m.len() <= 64 && m.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    let (own, gpt) = (|l: &[u8]| Llm::of(l) == Some(Llm::DEFAULT), |l: &[u8]| Llm::of(l).is_some_and(|l| l != Llm::DEFAULT && l.usage_from_cli()));
    match w[..] {
        [b"tab", b"use", t, l] | [b"tab", b"use", t, l, b"--check"] => cell(t) && (own(l) || gpt(l)),
        [b"tab", b"use", t, l, b"--model", m] => cell(t) && gpt(l) && word(m),
        _ => false,
    }
}

/// the steps kit sync runs as kit again (sync_run.rs, addrm.rs, deps.rs, run.rs: parts.run)
const SYNC_STEPS: [&str; 17] = [
    "sync-fetch", "sync-want", "sync-plan", "sync-tail", "sync-rules", "sync-dir", "sync-compact", "block-plan", "sync-blocks",
    "sync-skills", "sync-mcp-json", "sync-claude-mcp", "sync-codex", "sync-hooks", "sync-plugins", "claude-settings", "ver-record",
];

/// a tab's name after <machine>/ (far.rs: an hc terminal, a kit tab's name, or the user's name sanitized)
fn tab_name_ok(n: &[u8]) -> bool {
    !n.is_empty() && n.len() <= 64 && n[0] != b'.' && n[0] != b'-' && n.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

/// the name of the machine whose core id is ID, in this core's machine list
fn named(id: &str) -> Option<String> {
    let (ok, o, _) = crate::sh::Sh::new(crate::Kit::from_env().conf).hc(&[b"machine", b"ls", b"--json"]);
    let mut m: std::collections::BTreeMap<i64, (Vec<u8>, Vec<u8>)> = Default::default();
    for (p, v) in crate::sh::leaves(&o).into_iter().filter(|_| ok) {
        if p.len() == 3 && p[0] == b"machines" && (p[2] == b"id" || p[2] == b"name") {
            let e = m.entry(crate::sh::n10(&p[1])).or_default();
            let v = v.into_iter().filter(|&c| c != b'"').collect();
            if p[2] == b"id" { e.0 = v } else { e.1 = v }
        }
    }
    m.into_values().find(|(i, n)| i == id.as_bytes() && !n.is_empty()).map(|(_, n)| String::from_utf8_lossy(&n).into_owned())
}

/// (#961) office.conf's desk=a,b lists machine M: the owner's own computer
pub fn desk_lists(sh: &crate::sh::Sh, m: &[u8]) -> bool {
    sh.office_get("desk").split(|&c| c == b',').any(|x| x.trim_ascii() == m)
}

/// HC_PEER set: the env made safe and ARGS checked; Err: why it is refused, in plain words
pub fn guard(args: &[Vec<u8>]) -> Result<(), String> {
    let Some(peer) = std::env::var_os("HC_PEER").filter(|v| !v.is_empty()) else { return Ok(()) };
    let peer = String::from_utf8_lossy(peer.as_encoded_bytes()).into_owned();
    // (#150) the steps of a sync this one let through (sync-fetch, with its own KIT_*): HC_PEER_OK, set below when it passed;
    // core drops every HC_* another machine sends, so only a checked kit here can have set it. Only these: any other kit it runs
    // is checked again (t1h: event ci's task act done with no tab would mark anyone's action)
    let own = args.first().is_some_and(|a| SYNC_STEPS.iter().any(|s| a == s.as_bytes()));
    if own && std::env::var_os("HC_PEER_OK").is_some_and(|v| v.as_encoded_bytes() == peer.as_bytes()) {
        return Ok(());
    }
    // (#150 action 70) the task act done a CI green runs for the commit's Action: (ev.rs, no tab, KIT_AUTODONE) after a kit event
    // ci this one let through from a ci_from machine: HC_PEER_CI, set below; only that exact form
    let ci_done = args.len() == 7 && args[0] == b"task" && args[1] == b"act" && args[4] == b"done" && args[5] == b"--proof";
    if ci_done && std::env::var_os("KIT_AUTODONE").is_some_and(|v| v == "1") && std::env::var_os("HC_PEER_CI").is_some_and(|v| v.as_encoded_bytes() == peer.as_bytes()) {
        return Ok(());
    }
    let raw = peer.clone();
    // (#961) KIT_DESK=1: that machine's kit found no tab over who ran it (far.rs: its owner's own window there); read before the KIT_* go
    let desk = std::env::var_os("KIT_DESK").is_some_and(|v| v == "1");
    // (#150 action 51) a line that machine's core dialed in on is named here by its core id (core.json): its name is the one this
    // core's machine list gives that id (core sets HC_PEER, the caller can't)
    let peer = match peer.len() == 32 && peer.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        true => named(&peer).ok_or_else(|| format!("HC_PEER 是 core id（{peer}），這台的 hc machine ls 沒有這一台，不做"))?,
        false => peer,
    };
    // (#961) a machine that dials in is called by its own core's name (my-laptop-core) where the cards call it by another
    // (laptop): this machine's office.conf peer.<the core's name>=<the cards' name>. Read here only, never sent
    let al = crate::sh::Sh::new(crate::Kit::from_env().conf).office_get(&format!("peer.{peer}"));
    let peer = if al.is_empty() { peer } else { String::from_utf8_lossy(&al).into_owned() };
    // (core's machine names: addr.rs check_name)
    if !peer.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) || !peer.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_.".contains(&c)) {
        return Err(format!("HC_PEER 不是機器名稱（{peer}），不做"));
    }
    // (page_arg reads <machine>:<path> only for [a-z0-9-] names: another one's would be read as a path here)
    let peer_paths = peer.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    let drop: Vec<_> = std::env::vars_os().map(|(k, _)| k).filter(|k| k.to_string_lossy().to_ascii_uppercase().starts_with("KIT_") && !KEEP.iter().any(|x| k.to_string_lossy().eq_ignore_ascii_case(x))).collect();
    for k in drop {
        std::env::remove_var(k);
    }
    // the cards are here (no hop on to a third machine)
    std::env::set_var("KIT_TASKS_HERE", "1");
    // (KIT_SHOT_IN not forced: with it a --page <peer>:<path> reads stdin, which a call without hc exec -i may never close)
    let shot_in = std::env::var_os("KIT_SHOT_IN").is_some_and(|v| v == "1");
    let (tab_pre, path_pre) = (format!("{peer}/"), format!("{peer}:"));
    // (who it is: KIT_TAB alone; a core started in one of this machine's tabs would have its HC_TERMINAL_ID)
    std::env::remove_var("HC_TERMINAL_ID");
    let tab = std::env::var_os("KIT_TAB").unwrap_or_default();
    // (#297 action 289, t10v) a machine with no line of its own here carried by PEER (win-build's kit-relay through home): only
    // the ones this machine's office.conf lists (relay.<peer>=a,b; core passes no AGENTKIT_CONFIG), never this machine; a tab of
    // one is no approver (KIT_PEER_RELAY: task_w.rs reviewer_ok) and its answers are the terminal's, as PEER's own
    let relayed = |m: &[u8]| {
        let sh = crate::sh::Sh::new(crate::Kit::from_env().conf);
        let here = sh.this_machine();
        m != here.as_slice() && !m.eq_ignore_ascii_case(&crate::pending::host()) && sh.office_get(&format!("relay.{peer}")).split(|&c| c == b',').any(|x| x.trim_ascii() == m)
    };
    let tb = tab.as_encoded_bytes();
    let carried = tb.iter().position(|&c| c == b'/').filter(|&i| &tb[..i] != peer.as_bytes() && relayed(&tb[..i]) && tab_name_ok(&tb[i + 1..]));
    if !tab.is_empty() && carried.is_none() && !tb.strip_prefix(tab_pre.as_bytes()).is_some_and(tab_name_ok) {
        return Err(format!("{peer} 叫的 kit 只能是 {peer} 的格（KIT_TAB={}）：不能用別台的格的名義寫卡、答題", tab.to_string_lossy()));
    }
    if carried.is_some() {
        std::env::set_var("KIT_PEER_RELAY", &peer);
    }
    // (#961) desk=a,b in this machine's office.conf: the owner's own computers, the cards kept here for them. Their Kit panel asks as
    // the panel here does: as the owner (no tab), --from desktop kept, the patrol and the list of what waits for them read and
    // cleared. Never one carried by it (relay.<peer>); the flags below are refused all the same
    let desk = desk && carried.is_none() && desk_lists(&crate::sh::Sh::new(crate::Kit::from_env().conf), peer.as_bytes());
    if agent_read(args) {
        // (#796) a far context --detail estimates from the transcript: it never starts Claude Code here to ask
        if args.iter().any(|a| a == b"--detail") {
            std::env::set_var("KIT_CTX_PROBE", "0");
        }
        return Ok(());
    }
    let w = |i: usize| args.get(i).map_or("", |a| std::str::from_utf8(a).unwrap_or("\u{fffd}"));
    let bare = BARE.iter().any(|b| b.len() == args.len() && b.iter().enumerate().all(|(i, x)| w(i) == *x)) || (w(0) == "tab" && ["show", "pics"].contains(&w(1)))
        // (#1362) A second machine.exec to finish the account read inside its own Job. No caller options.
        || (args.len() == 3 && w(0) == "status" && w(1) == "--json" && w(2) == "--refresh-codex" && crate::provider_usage::scoped())
        // (#659) the Kit mod's status --json --since-hash <its last hash> (kit api 1.67): the same read, unchanged said as {"same": true}
        || (args.len() == 4 && w(0) == "status" && w(1) == "--json" && w(2) == "--since-hash")
        // (#693) and its --lite, the same with less of each done act
        || (args.len() == 5 && w(0) == "status" && w(1) == "--json" && w(2) == "--lite" && w(3) == "--since-hash");
    // (#962) every cell's notices: read, or one ended (a phone's); sent only on the cards' machine
    let bare = bare || (w(0) == "office" && w(1) == "all" && ((args.len() == 3 && w(2) == "--json") || (w(2) == "--end" && args.len() > 3 && crate::sh::digits(&args[3]) && (args.len() == 4 || (args.len() == 5 && w(4) == "--json")))));
    // (#1504) the Kit panel of a computer listed in this machine's office.conf use_from=a,b: which LLM a cell here uses, these
    // words exactly (--check there runs no command); no tab said, nor one carried by it. Then as pressed on the panel here
    if tab.is_empty() && use_words(args) && crate::sh::Sh::new(crate::Kit::from_env().conf).office_get("use_from").split(|&c| c == b',').any(|x| x.trim_ascii() == peer.as_bytes()) {
        std::env::set_var("KIT_TAB_PARENTS", "0");
        std::env::remove_var("HC_PEER");
        std::env::remove_var("KIT_TASKS_HERE");
        return Ok(());
    }
    let as_tab = AS_TAB.iter().any(|(c, subs)| w(0) == *c && subs.contains(&w(1)))
        // (#961) the Kit panel's two pages, read: these three words only (report takes a text, --file)
        || (args.len() == 3 && w(0) == "office" && ["report", "metrics"].contains(&w(1)) && w(2) == "--json")
        || (desk && ((w(0) == "office" && w(1) == "patrol" && args.len() == 3 && w(2) == "--json") || (w(0) == "recommend" && ["list", "take", "drop"].contains(&w(1)))));
    // (#1094) which mods that machine's Herdr window loaded: its own row only (task_w/mods.rs, by KIT_TAB's machine), the whole line
    let mods = crate::task_w::mods::peer_ok(args);
    if mods && tab.is_empty() {
        return Err(format!("{peer} 叫的 kit mods 要說是哪一台（KIT_TAB={tab_pre}…）：只能寫自己那台"));
    }
    if w(0) == "tab" && w(1) == "use" {
        return Err(format!("這台還沒開放從 {peer} 換 Claude 或 GPT（office.conf 的 use_from 沒有 {peer}，或說法不對）：這台不做「kit tab use」"));
    }
    if !bare && !as_tab && !mods {
        return Err(format!(
            "{peer} 叫的 kit 這台不做「kit {}」：別台只能叫任務卡、題目（task、pending）、頻道的 list／show／say／reply／order、自己 join／leave、office say、office mine（只看）、office report／metrics --json（只看）、office all --json／--end、event ci／scratch／pr／deploy／on、tab list --json／show／pics、一格的 list --json／context／note --pid --json（只讀）、mods loaded／open／list --json（只寫自己那台），和 --version、api、status --json、self-update、不帶參數的 sync",
            [w(0), w(1)].join(" ").trim()
        ));
    }
    if as_tab && tab.is_empty() && !desk {
        return Err(format!("{peer} 叫的 kit 要說是 {peer} 的哪一格（KIT_TAB={tab_pre}<格>）：沒說的不能寫卡、答題"));
    }
    // (#150, t10v on f90ab023) kit event ci／deploy says a CI run's result and wakes the tabs waiting on it: with ci_from=a,b in
    // this machine's office.conf, only those machines' own calls (its CI's; t1h: not one carried by them, relay.<peer>); not
    // set: any, as before
    let mut ci_ok = false;
    if w(0) == "event" && (w(1) == "ci" || w(1) == "deploy") {
        let ci = crate::sh::Sh::new(crate::Kit::from_env().conf).office_get("ci_from");
        ci_ok = !ci.trim_ascii().is_empty();
        if ci_ok && (carried.is_some() || !ci.split(|&c| c == b',').any(|x| x.trim_ascii() == peer.as_bytes())) {
            return Err(format!("kit event {} 只收 CI 那台自己發的（office.conf 的 ci_from={}）：{peer} 不在裡面，或是經它轉送的別台", w(1), String::from_utf8_lossy(ci.trim_ascii())));
        }
    }
    if !desk && w(0) == "office" && args.iter().any(|a| a == b"--by-owner") {
        return Err("kit office say --by-owner 是用負責人的名義說，別台叫的不做".into());
    }
    // (office mine's cleared list is one for the office: a --clear here hides it from every tab)
    if !desk && w(0) == "office" && w(1) == "mine" && args.iter().any(|a| a == b"--clear" || a.starts_with(b"--clear=")) {
        return Err("kit office mine --clear 清的是全辦公室共用的清單（每格都看不到了），別台叫的只能看（--json、--cleared）".into());
    }
    if w(0) == "channel" && (w(1) == "join" || w(1) == "leave") {
        let me = tab.as_encoded_bytes();
        let ag = args.iter().enumerate().filter_map(|(i, a)| if a == b"--agent" { Some(args.get(i + 1).map_or(&b""[..], |v| v.as_slice())) } else { a.strip_prefix(b"--agent=") });
        if ag.clone().any(|v| v != me) {
            return Err(format!("別台叫的 kit channel {} 只能加減自己（--agent {}）：別格要它自己加，或在放卡那台加", w(1), tab.to_string_lossy()));
        }
    }
    if w(0) == "task" && w(1) == "list" && args.iter().any(|a| a == b"--patrol" || a == b"--autodone" || a == b"--status") {
        return Err("kit task list --patrol、--autodone、--status 是這台自己巡邏、狀態列用的，別台叫的不做".into());
    }
    // (far_stopcheck's; --hook reads a Stop hook's JSON on stdin, its transcript_path a file here, and does its side actions)
    if w(0) == "task" && w(1) == "stopcheck" && !(args.len() == 2 || (args.len() == 3 && (w(2) == "--json" || w(2) == "--later")) || (args.len() == 4 && w(2) == "--put-off" && !args[3].is_empty() && args[3].iter().all(u8::is_ascii_digit))) {
        return Err("別台叫的 kit task stopcheck 只收 --json、--put-off <秒>：--hook、--mid 是這台的 agent 自己的 Stop hook 用的".into());
    }
    // (t10v 2bba786) the whole line, -- too: a -- may be a flag's value (--then -- --check …), after it kit may read flags still
    for (i, a) in args.iter().enumerate() {
        // (--x=v too, though kit reads only --x v: whatever reads it later)
        let (f, v) = match a.iter().position(|&c| c == b'=').filter(|_| a.starts_with(b"--")) {
            Some(k) => (&a[..k], Some(&a[k + 1..])),
            None => (&a[..], args.get(i + 1).map(|x| x.as_slice())),
        };
        let v = v.unwrap_or_default();
        let why = match f {
            b"--check" => "--check 會在這台用 sh 跑那段指令；別台叫的 kit 不在這台跑指令（要偵測做好了沒，在你那台自己檢查再 kit pending done）",
            b"--pid" => "--pid 是這台的程式號碼，別台叫的用不到",
            b"--shot" if !shot_in => "--shot 只收跟著送來的圖（KIT_SHOT_IN=1，內容在 stdin）；這台的檔不讓別台叫的 kit 指定",
            // (#150 action 31 ②) checked on the reviewer's machine, sent here as its --page
            b"--record" => "--record 在你那台核過紀錄、轉成 --page 送來；別台叫的 kit 不收（不讀這台的檔）",
            b"--file" | b"--read" => "--file、--read 會讀這台的檔或 repo；別台叫的 kit 只收它自己送來的內容（在你那台算好再送）",
            // (https only: a link on jay's question from another machine, not a plain http one)
            // (#829) kit task design --page NAME: one of that card's kept pages, by its plain name; design_cmd reads only <N>.pages/NAME
            b"--page" if w(0) == "task" && w(1) == "design" && !v.is_empty() && !v.starts_with(b".") && !v.starts_with(b"-") && !v.iter().any(|c| b"/\\:".contains(c) || c.is_ascii_control()) => continue,
            b"--page" | b"--open" if !(v.starts_with(b"https://") || (peer_paths && v.starts_with(path_pre.as_bytes()) && v.len() > path_pre.len())) => {
                return Err(format!("{} 只收 https 網址或 {path_pre}<路徑>（你那台的檔，內容跟著送來）：這台的檔和 http 網址不讓別台叫的 kit 指定（{}）", String::from_utf8_lossy(f), String::from_utf8_lossy(v)));
            }
            b"--in" | b"--tab" if !v.strip_prefix(tab_pre.as_bytes()).is_some_and(tab_name_ok) => {
                return Err(format!("{} 只能是 {tab_pre}<格>：{peer} 叫的 kit 不能指定別台的格（{}）", String::from_utf8_lossy(f), String::from_utf8_lossy(v)));
            }
            _ => continue,
        };
        return Err(why.to_string());
    }
    // (#961) from here on the same as asked at this computer: no tab, not another machine's. What came on stdin (KIT_SHOT_IN) is
    // read only for a far call: those stay one, by its owner
    if desk && as_tab && w(0) != "event" {
        for k in ["KIT_TAB", "KIT_AGENT", "KIT_TAB_TASK"] {
            std::env::remove_var(k);
        }
        std::env::set_var("KIT_TAB_PARENTS", "0");
        if !shot_in {
            std::env::remove_var("HC_PEER");
            std::env::remove_var("KIT_TASKS_HERE");
        }
        return Ok(());
    }
    // (t10v on f244cf34) only a bare kit sync hands its steps the mark: nothing else checked here runs them
    if args.len() == 1 && args[0] == b"sync" {
        std::env::set_var("HC_PEER_OK", raw);
    } else if ci_ok && w(1) == "ci" {
        // (only a listed machine's own event ci gets here with ci_ok: its green marks the commit's Action: done)
        std::env::set_var("HC_PEER_CI", raw);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// every kit the sync runs again (go(&[b"…"]), run(&[b"…"]) in these files) is in SYNC_STEPS, and nothing else is (#150:
    /// sync-skills, then claude-settings and ver-record were missed)
    #[test]
    fn sync_steps_are_the_ones_sync_runs() {
        let src = [include_str!("addrm.rs"), include_str!("sync_run.rs"), include_str!("deps.rs"), include_str!("run.rs")].concat();
        let mut seen = std::collections::BTreeSet::new();
        for pre in ["go(&[b\"", "run(&[b\""] {
            for w in src.split(pre).skip(1) {
                seen.insert(&w[..w.find('"').unwrap()]);
            }
        }
        let want: std::collections::BTreeSet<&str> = super::SYNC_STEPS.into_iter().collect();
        assert_eq!(seen, want);
    }
}
