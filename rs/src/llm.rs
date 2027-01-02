//! Which agent program (LLM) a cell runs, and what kit has to do differently for it. Every other file asks here why it does a
//! thing for one and not for another, never by the program's name (the test at the end counts what is left); one more program is
//! one more line in the enum and in ALL, and the compiler then names each question not answered for it. No `_ =>` below.
//! A tool's name in a file (tab.tsv, relaunch.tsv, kit list --json) may be empty or one kit does not know: of() says None, and
//! does() says no to every question about it.

use crate::card::B;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Llm {
    Claude,
    Codex,
    Omp,
}
use Llm::*;

/// the program TOOL names does F (a name kit does not know, or none: no)
pub fn does(tool: &[u8], f: fn(Llm) -> bool) -> bool {
    Llm::of(tool).is_some_and(f)
}
/// the same of hc's name for it (claude-code, pi)
pub fn app_does(app: &[u8], f: fn(Llm) -> bool) -> bool {
    Llm::of_app(app).is_some_and(f)
}
/// hc's name for it (claude-code, pi) as kit's; any other as it is
pub fn canon(t: B) -> B {
    Llm::of_app(&t).map_or(t, |l| l.bytes().to_vec())
}

// ---------- which one ----------
impl Llm {
    /// in the order kit names them (kit list --json's installed, kit sync's plugins)
    pub const ALL: [Llm; 3] = [Claude, Codex, Omp];
    /// kit run's with no --tool
    pub const DEFAULT: Llm = Claude;

    /// its name in kit's files and arguments, and its command
    pub const fn name(self) -> &'static str {
        match self {
            Claude => "claude",
            Codex => "codex",
            Omp => "omp",
        }
    }
    pub const fn bytes(self) -> &'static [u8] {
        self.name().as_bytes()
    }
    /// its name in a sentence
    pub const fn said(self) -> &'static str {
        match self {
            Claude => "Claude",
            Codex => "Codex",
            Omp => "omp",
        }
    }
    /// its full name
    pub const fn title(self) -> &'static str {
        match self {
            Claude => "Claude Code",
            Codex => "Codex",
            Omp => "omp",
        }
    }
    pub fn of(t: &[u8]) -> Option<Llm> {
        Self::ALL.into_iter().find(|l| l.bytes() == t)
    }
    /// what hc calls it when that is not kit's name
    const fn app(self) -> Option<&'static str> {
        match self {
            Claude => Some("claude-code"),
            Codex => None,
            Omp => Some("pi"),
        }
    }
    /// who it is in a report of its state (OSC 7501's app, hc report --app): the name it gives itself there
    pub fn reports_as(self) -> &'static str {
        self.app().unwrap_or(self.name())
    }
    /// its state is told by kit's hooks too: one that asked the terminal too late as it started says nothing of it by itself
    pub const fn state_by_hooks(self) -> bool {
        match self {
            Claude | Codex => true,
            Omp => false,
        }
    }
    /// by hc's name or kit's
    pub fn of_app(t: &[u8]) -> Option<Llm> {
        Self::of(t).or_else(|| Self::ALL.into_iter().find(|l| l.app().is_some_and(|a| a.as_bytes() == t)))
    }
    /// ... of a cell a meeting or a notice to all goes to (hc's pi is not one)
    pub fn of_told(t: &[u8]) -> Option<Llm> {
        Self::of_app(t).filter(|l| *l != Omp || Self::of(t).is_some())
    }
    /// its file names as a program of its own
    const fn exes(self) -> &'static [&'static str] {
        match self {
            Claude => &["claude", "claude.exe"],
            Codex => &["codex", "codex.exe"],
            Omp => &["omp", "omp.exe"],
        }
    }
    /// ... as what node or a shell runs
    const fn scripts(self) -> &'static [&'static str] {
        match self {
            Claude => &["claude", "claude.js", "cli.js"],
            Codex => &["codex", "codex.js"],
            Omp => &["omp"],
        }
    }
    /// a process whose command starts with the words W1 W2 (their last part after /) is one of it
    pub fn runs_as(self, w1: &[u8], w2: &[u8]) -> bool {
        let has = |v: &[&str], w: &[u8]| v.iter().any(|x| x.as_bytes() == w);
        has(self.exes(), w1) || has(self.scripts(), w2)
    }
    /// the one a word of a command (its last part after /) is
    pub fn of_word(w: &[u8]) -> Option<Llm> {
        Self::ALL.into_iter().find(|l| l.runs_as(w, w))
    }
}

// ---------- what kit does with its cell ----------
impl Llm {
    /// kit keeps its logins (kit claude-token's slots), gives it one as it starts and moves its cell off one at its limit
    pub const fn account_by_kit(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// kit picks its model: the tab's own, the newest of the family its conversation was on
    pub const fn model_by_kit(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// a card can say which account and model its cell works on (kit task act --account, --model)
    pub const fn set_by_card(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// kit can end it and open it again on the same conversation, nobody at the keyboard (relaunch.tsv, kit tab resume)
    pub const fn reopened_by_kit(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// kit puts it in another's place in a cell: tab.tsv's session is still that one's conversation, to go back to
    pub const fn stands_in(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
    /// kit learns its conversation's id (its SessionStart hook, its own files) and keeps it as tab.tsv's session
    pub const fn session_kept(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// kit types /clear to it and then what to do: a round with nothing of the last one in it
    pub const fn cleared_by_kit(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// kit knows what its screen says: the menu at its usage limit, its login page, a menu that holds messages
    pub const fn screen_known(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// its own CLI says how much of its account is used (kit status --json's codex_account)
    pub const fn usage_from_cli(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
    /// its sandbox shows no processes: kit note files what it writes under its thread's id
    pub const fn notes_by_thread(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
    /// (Windows) npm puts it in %APPDATA%\npm, which a program started before that is on PATH does not see
    pub const fn found_in_npm(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
}

// ---------- how it starts ----------
impl Llm {
    /// it has an auto mode that can refuse what would need a prompt (office.conf claude.prompts=refuse)
    pub const fn has_auto_mode(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// it stops at questions as it starts (trust this folder, a folder added, a plugin menu) unless its settings answer them
    pub const fn asks_at_start(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// it keeps a memory of its own, in the folder kit gives it
    pub const fn keeps_memory(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// its SessionStart hook says why it starts (a compaction too), and what kit prints there is put before it
    pub const fn told_at_start(self) -> bool {
        match self {
            Claude | Codex => true,
            Omp => false,
        }
    }
    /// its conversations belong to the login that had them: another's stops at a question only a person answers
    pub const fn convs_by_account(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// X among its arguments goes back to a conversation it had
    pub fn resume_arg(self, x: &[u8]) -> bool {
        let r = matches!(x, b"-r" | b"--resume" | b"-c" | b"--continue") || x.starts_with(b"--resume=");
        match self {
            Claude => r,
            Codex => x == b"resume",
            Omp => r || x == b"--session" || x.starts_with(b"--session="),
        }
    }
    /// where the skills go in a folder kit gives it
    pub const fn skills_sub(self) -> &'static str {
        match self {
            Claude => ".claude/skills",
            Codex | Omp => "skills",
        }
    }
    /// no argument gives it a skills folder: its instructions list them
    pub const fn skills_in_prompt(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
    /// its MCP servers come in a JSON file (else each is an argument)
    pub const fn mcp_by_file(self) -> bool {
        match self {
            Claude | Omp => true,
            Codex => false,
        }
    }
    /// it asks kit before each call of any tool (tools.seen_urls; Codex's of a role with limits go by way of kit mcp-gate)
    pub const fn asks_before_calls(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
}

// ---------- its conversation's record ----------
impl Llm {
    /// the record names the tools it was given
    pub const fn logs_tools(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// its sub-agents' records are files of their own beside it (…/subagents/*.jsonl)
    pub const fn logs_subagents(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// an MCP tool's name there runs its server's name and the tool's together: only the servers' names tell them apart
    pub const fn mcp_names_run_on(self) -> bool {
        match self {
            Omp => true,
            Claude | Codex => false,
        }
    }
    /// what is on the screen can be a background job another process works on
    pub const fn parks_jobs(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
}

// ---------- kit's rules, skills, MCP and plugins in it ----------
impl Llm {
    /// one already open reads a skill added to its tab
    pub const fn reads_new_skills(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// one already open is told of a rule added or taken out
    pub const fn told_of_rules(self) -> bool {
        match self {
            Claude | Omp => true,
            Codex => false,
        }
    }
    /// what one already open needs for a new KIND: relaunch, reload (/reload-plugins) or none. HOOKS: a plugin that brings some;
    /// MCP_PLUGIN: kit gives the MCP servers as plugins (claude_mcp)
    pub fn needs_for(self, kind: &[u8], hooks: bool, mcp_plugin: bool) -> &'static str {
        match (self, kind) {
            (Claude, b"plugin") => "reload",
            (Claude, b"mcp") if mcp_plugin => "reload",
            (Claude, b"mcp" | b"rule") => "relaunch",
            (Codex, b"plugin" | b"mcp") => "relaunch",
            (Omp, b"plugin") if hooks => "relaunch",
            (Omp, b"skill" | b"plugin" | b"mcp") => "reload",
            (Omp, b"rule") => "relaunch",
            (Claude | Codex | Omp, _) => "none",
        }
    }
    /// /reload-plugins ends the hooks of a plugin taken out
    pub const fn reload_ends_hooks(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// its --scope for a plugin only one folder has; None: it takes plugins for the whole account only
    pub const fn folder_scope(self) -> Option<&'static str> {
        match self {
            Claude => Some("local"),
            Codex => None,
            Omp => Some("project"),
        }
    }
    pub const fn plugins_by_folder(self) -> bool {
        self.folder_scope().is_some()
    }
    /// it asks to trust a plugin's hooks (kit answers for a signed one)
    pub const fn asks_hook_trust(self) -> bool {
        match self {
            Codex => true,
            Claude | Omp => false,
        }
    }
    /// kit's MCP servers can reach it as plugins (state.tsv's mcp.claude)
    pub const fn mcp_as_plugin(self) -> bool {
        match self {
            Claude => true,
            Codex | Omp => false,
        }
    }
    /// a skill is kept from it in a yaml list, which kit may not be able to edit
    pub const fn blocks_in_yaml(self) -> bool {
        match self {
            Omp => true,
            Claude | Codex => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// what is left of comparing a program's name, each file's count exactly: a subcommand or a settings key that is called
    /// claude, a table's value, another tool's word. Not to grow: a new one asks llm.rs. One gone: its number down here
    const LEFT: &[(&str, usize)] = &[
        ("claude_token.rs", 1),   // kit claude-token omp
        ("main.rs", 1),           // kit tab claude
        ("provider_usage.rs", 1), // Codex's answer: which limit
        ("sync_blocks.rs", 1),    // blocked.tsv's target: omp, no file
        ("sync_codex.rs", 1),     // block-plan's rows for the file it writes
        ("task_w.rs", 2),         // kit task set N claude
        ("task_w/far.rs", 1),     // the same
        ("uninstall.rs", 1),      // state.tsv's compact claude
    ];

    #[test]
    fn names() {
        for l in Llm::ALL {
            assert_eq!(Llm::of(l.bytes()), Some(l));
            assert_eq!(Llm::of_word(l.bytes()), Some(l));
        }
        assert_eq!([&b""[..], b"claude ", b"Claude", b"pi", b"claude-code"].map(Llm::of), [None; 5]);
        assert_eq!([&b"claude-code"[..], b"claude", b"codex", b"omp", b"pi", b"", b"zsh"].map(Llm::of_app), [Some(Claude), Some(Claude), Some(Codex), Some(Omp), Some(Omp), None, None]);
        assert_eq!([&b"claude-code"[..], b"claude", b"codex", b"omp", b"pi", b"", b"zsh"].map(Llm::of_told), [Some(Claude), Some(Claude), Some(Codex), Some(Omp), None, None, None]);
        assert_eq!([&b"claude-code"[..], b"pi", b"codex", b"", b"zsh"].map(|t| canon(t.to_vec())), [&b"claude"[..], b"omp", b"codex", b"", b"zsh"]);
        assert_eq!([&b"claude.js"[..], b"cli.js", b"codex.exe", b"codex.js", b"omp.exe", b"omp.js", b"node", b""].map(Llm::of_word), [Some(Claude), Some(Claude), Some(Codex), Some(Codex), Some(Omp), None, None, None]);
        // (as claude_pid asks: cli.js after node, not a program called so)
        assert!(Claude.runs_as(b"node", b"cli.js") && Claude.runs_as(b"claude", b"") && !Claude.runs_as(b"cli.js", b"") && !Claude.runs_as(b"node", b"claude.exe"));
    }
    #[test]
    fn a_name_not_known_does_nothing() {
        for t in [&b""[..], b"gemini", b"claude-code"] {
            assert!(!does(t, Llm::account_by_kit) && !does(t, Llm::reopened_by_kit) && !does(t, |l| !l.plugins_by_folder()));
        }
        assert!(app_does(b"claude-code", Llm::screen_known) && !app_does(b"pi", Llm::screen_known) && !app_does(b"", Llm::screen_known));
    }
    #[test]
    fn resume_args() {
        let t = |x: &str| Llm::ALL.map(|l| l.resume_arg(x.as_bytes()));
        for x in ["-r", "--resume", "-c", "--continue", "--resume=ab"] {
            assert_eq!(t(x), [true, false, true], "{x}");
        }
        assert_eq!(t("resume"), [false, true, false]);
        assert_eq!([t("--session"), t("--session=ab")], [[false, false, true]; 2]);
        assert_eq!([t("--resumed"), t("ab"), t("")], [[false; 3]; 3]);
    }
    #[test]
    fn needs() {
        let n = |k: &str, hooks, plug| Llm::ALL.map(|l| l.needs_for(k.as_bytes(), hooks, plug));
        assert_eq!(n("skill", false, false), ["none", "none", "reload"]);
        assert_eq!(n("rule", false, false), ["relaunch", "none", "relaunch"]);
        assert_eq!(n("mcp", false, false), ["relaunch", "relaunch", "reload"]);
        assert_eq!(n("mcp", false, true), ["reload", "relaunch", "reload"]);
        assert_eq!(n("plugin", false, false), ["reload", "relaunch", "reload"]);
        assert_eq!(n("plugin", true, false), ["reload", "relaunch", "relaunch"]);
        assert_eq!(n("agent", true, true), ["none"; 3]);
    }

    /// how many times line L compares or picks by a program's name: "claude" (b"…" too) next to == or !=, in a pattern, in
    /// matches!, in a list of names; or Llm::X next to == or !=, in matches! or an if let (a match on Llm that names them all: fine)
    fn compares(l: &str) -> usize {
        let l = l.trim_start();
        if l.starts_with("//") {
            return 0;
        }
        let arrow = l.find("=>").unwrap_or(0);
        let arm = l.starts_with(['"', '(', '|']) || l.starts_with("b\"") || l.starts_with("Some(");
        let mut n = 0;
        for (w, lit) in ["claude", "claude-code", "codex", "omp"].map(|x| (format!("\"{x}\""), true)).into_iter().chain(["Claude", "Codex", "Omp"].map(|x| (format!("Llm::{x}"), false))) {
            for (i, _) in l.match_indices(&w) {
                let end = i + w.len();
                if !lit && l[end..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let before = l[..i].trim_end_matches(['b', 'r', '#', '"', '&', '*', '(', ' ']).trim_end_matches("Some").trim_end_matches(['&', '(', ' ']);
                let after = l[end..].trim_start_matches("[..]").trim_start_matches(['"', '#', ')', ' ']);
                let list = after.strip_prefix(',').is_some_and(|r| ["claude", "codex", "omp"].iter().any(|x| r.trim_start_matches([' ', '&', 'b']).starts_with(&format!("\"{x}\""))));
                let of_list = ["claude", "codex", "omp"].iter().any(|x| before.trim_end_matches([',', ' ']).trim_end_matches("[..]").ends_with(&format!("\"{x}\"")));
                let in_matches = l[..i].rfind("matches!(").is_some_and(|m| l[m + 8..i].matches('(').count() > l[m + 8..i].matches(')').count());
                if before.ends_with("==") || before.ends_with("!=") || after.starts_with("==") || after.starts_with("!=") || in_matches || (lit && (list || of_list || (after.starts_with('|') && !after.starts_with("||")) || (arm && i < arrow))) || (!lit && l[..i].contains("if let ")) {
                    n += 1;
                }
            }
        }
        n
    }
    /// how many `_ =>` come after Llm::X in the same match: one more program would go there unasked
    fn swallows(src: &str) -> usize {
        let (mut arm, mut n) = (None, 0);
        for l in src.lines().filter(|l| !l.trim().is_empty()) {
            let (t, ind) = (l.trim_start(), l.len() - l.trim_start().len());
            if t.trim_start_matches("(").trim_start_matches("Some(").starts_with("Llm::") && t.contains("=>") {
                arm = Some(ind);
            } else if arm.is_some_and(|a| ind < a) {
                arm = None;
            } else if arm == Some(ind) && ["_ =>", "_ if ", "(_, "].iter().any(|x| t.starts_with(x)) {
                n += 1;
            }
        }
        n
    }
    /// SRC without its test modules (#[cfg(test)] mod … to the } that closes it)
    fn no_tests(src: &str) -> String {
        let (mut o, mut skip, mut ls) = (String::new(), false, src.lines().peekable());
        while let Some(l) = ls.next() {
            skip |= l == "#[cfg(test)]" && ls.peek().is_some_and(|n| n.starts_with("mod "));
            if !skip {
                o += l;
                o.push('\n');
            }
            skip &= l != "}";
        }
        o
    }
    #[test]
    fn sees_a_comparison() {
        for l in [
            r#"if tool == b"claude" && x {"#, r#"} else if tool != "codex" {"#, r#"if b"omp" == t {"#, r#""claude" => 1,"#, r#"b"codex" if x => 1,"#, r#"(b"claude", b"skill") => 1,"#,
            r#"Some(b"omp") => {}"#, r#"matches!(t, b"claude" | b"x")"#, r#"let x = t == Some(Llm::Claude);"#, r#"if l != Llm::Omp {"#, r#"if let Some(Llm::Codex) = l {"#, r#"matches!(l, Llm::Claude)"#,
            r#"if a == b"claude-code" {"#, r##"if id != br#""codex""# {"##,
        ] {
            assert_eq!(compares(l), 1, "{l}");
        }
        assert_eq!(compares(r#"for t in ["claude", "codex", "omp"] {"#), 3);
        assert_eq!(compares(r#"for t in [&b"claude"[..], b"omp"] {"#), 2);
        assert_eq!(swallows("match l {\n    Llm::Claude => {\n        x\n    }\n    _ => y,\n}\nmatch x {\n    1 => 2,\n    _ => 3,\n}\n"), 1);
        assert_eq!(swallows("match l {\n    Some(Llm::Claude) => match x {\n        1 => 2,\n        _ => 3,\n    },\n    Some(Llm::Codex | Llm::Omp) | None => 4,\n}\n"), 0);
        for l in [r#"if has(d, "omp") || x {"#, r#"// tool == "claude""#, r#"Command::new("claude").args(["plugin"])"#, r#"st.get(b"compact", b"claude")"#, "Llm::Claude => 1,", "Some(Llm::Codex) | None => 1,", r#"c.arg("claude"); x == y"#, r#"f(b"claude", a == b)"#] {
            assert_eq!(compares(l), 0, "{l}");
        }
        assert_eq!(no_tests("a\n#[cfg(test)]\nmod t {\n    x\n}\nb\n#[cfg(test)]\nfn c() {\n}\n"), "a\nb\n#[cfg(test)]\nfn c() {\n}\n");
    }
    /// every file of rs/src but this one compares names as often as LEFT says, no more and no less
    #[test]
    fn only_llm_rs_compares_names() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (mut dirs, mut got) = (vec![src.clone()], Vec::new());
        while let Some(d) = dirs.pop() {
            for f in crate::nf::read_dir(&d).expect("rs/src").map(|e| e.unwrap().path()) {
                if f.is_dir() {
                    dirs.push(f);
                } else if f.extension().is_some_and(|x| x == "rs") && f != src.join("llm.rs") {
                    let s = no_tests(&crate::nf::read_to_string(&f).unwrap());
                    let n = s.lines().map(compares).sum::<usize>() + swallows(&s);
                    if n > 0 {
                        got.push((f.strip_prefix(&src).unwrap().to_str().unwrap().replace('\\', "/"), n));
                    }
                }
            }
        }
        got.sort();
        let left: Vec<(String, usize)> = LEFT.iter().map(|(f, n)| (f.to_string(), *n)).collect();
        assert_eq!(got, left, "a place that compares claude, codex or omp by name (left: counted now, right: LEFT in llm.rs): ask llm.rs why it differs instead, a method there");
    }
}
