//! (#1362) What a Codex kit puts in a Claude cell's place may not read or write, held by the system's sandbox and not by a hook
//! (a Codex hook that is gone, times out or fails lets the tool run, #1382). Made from the team's own deny list
//! (ctx/required-deny.txt, the one Claude's settings get), so there is one list; a line of it this cannot say: no fence, no swap.
//! Each path is tried before every swap (proof), with the very arguments the cell is then opened with.

use crate::llm::Llm;
use crate::sh::{cat, lines, p, pb, s, Sh, B};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// the permission profile's name in those arguments
const NAME: &str = "kitfence";

/// the sandbox here was seen to hold every kind of line (12/30: macOS; 12/31: Linux with bubblewrap let to open one). Windows was
/// not tried: no there
pub(crate) const HOLDS: bool = cfg!(any(target_os = "macos", target_os = "linux"));
/// bubblewrap's, by Codex 0.180.0 (12/31, tried): written is what is named, not all but what is shut; a path that is a link the
/// sandboxed one could put another in place of: it does not start (settle); one not there is an empty file, a .git an empty folder
/// (git goes by it), as long as a command runs; a folder read only stops nobody from a socket in it (sockets)
const LINUX: bool = cfg!(target_os = "linux");

/// what does something for others outside any sandbox (hc, herdr-app: the terminal's core reads any file, runs on any machine),
/// by its first words. ssh: its settings are shut (~/.ssh), and a name without them is tried at port 22, where a server may ban
/// the address for good. A script around one gets by these, as it does past Claude's list
const OUTSIDE: [&[&str]; 22] = [
    &["hc", "run"], &["hc", "exec"], &["hc", "file"], &["hc", "keys"], &["hc", "attach"], &["hc", "connect"], &["hc", "machine"], &["hc", "server"], &["hc", "update"], &["hc", "doc"], &["hc", "kill"], &["hc", "rm"],
    &["hc", "send", "--force"], &["herdr-app"], &["launchctl"], &["crontab"], &["at"], &["batch"], &["ssh"], &["scp"], &["sftp"], &["rsync"],
];
/// hc's own words let through by name (put_gate), and nothing else of it: a new one is refused until it is here
const HC: &str = "ls|get|read|wait|relations|put|report|label|templates|send|help|--help|--version";
/// what kit open tells the program it starts: 1 it is in kit's sandbox, 0 it is not. Its hooks run outside either way, and read it
pub(crate) const BOXED: &str = "KIT_BOXED";
pub(crate) const BOXED_TAB_CONTROL: &str = "這格在沙箱裡，不能自己重開或換家；請從小卡按，或請這台不在沙箱裡的格跑同一條";
#[cfg(target_os = "macos")]
pub(crate) fn caller_is_sandboxed() -> bool {
    crate::ps_mac::self_may_not_write(&crate::Kit::from_env().conf)
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn caller_is_sandboxed() -> bool {
    false
}
/// the words of OUTSIDE that CMD, a command of a cell in kit's sandbox, starts with somewhere (in bash -c '…' too); none: fine
pub(crate) fn outside(cmd: &[u8]) -> Option<String> {
    crate::shut::each(cmd, b"/", b"/", &|v, _| {
        let w: Vec<&[u8]> = v.iter().filter(|x| x.1 == 0).map(|x| x.0.as_slice()).collect();
        let w0 = w.first().map(|x| &x[x.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..])?;
        OUTSIDE.iter().find(|o| o[0].as_bytes() == w0 && o.iter().skip(1).zip(w.iter().skip(1)).filter(|(a, b)| a.as_bytes() == **b).count() == o.len() - 1).map(|o| o.join(" ").into_bytes())
    })
    .map(|x| s(&x))
}
/// git's ssh in such a cell (GIT_SSH_COMMAND)
pub(crate) const NO_SSH: &str = "sh -c 'echo \"kit: 這格在沙箱裡，不能直接用 ssh：要推分支或開 PR 跑 kit pr，由 kit 在外面代送\" >&2; exit 1'";
/// under HOME, run or read by a program that is in no sandbox (a shell, git, launchd, the Claude that comes back) with nobody
/// deciding it: read only. Programs too: the folders of PATH, and where what kit starts really is, are added (here)
const STARTS: &[&str] = &[
    ".zshenv", ".zprofile", ".zshrc", ".zlogin", ".zlogout", ".bash_profile", ".bashrc", ".profile", ".gitconfig", ".config/git", "Library/LaunchAgents", ".config/systemd", ".claude.json", ".claude/settings.json", ".claude/settings.local.json",
    ".claude/CLAUDE.md", ".claude/hooks", ".claude/plugins", ".claude/skills", ".claude/agents", ".claude/commands", ".agents", ".local/bin", "bin", ".local/lib", ".local/share/claude", ".local/share/herdr-core", ".local/share/agentkit", "Applications", ".omp",
    ".cache/agentkit", ".cargo", ".gradle", ".rustup", // (where kit builds itself, and what each shell and each build here reads or runs: GPT's own builds keep theirs in its folder, builds())
    ".local/state/herdr-core", ".config/herdr-core", ".config/herdr-app", // (what a cell is opened with again, a template's command, the App's mods)
];
/// Linux's own, of the same kind (.config/systemd is above), and those above that are a Mac's
const STARTS_LINUX: &[&str] = &[".config/environment.d", ".config/containers", ".config/autostart", ".local/share/systemd", ".local/share/dbus-1"];
const STARTS_MAC: &[&str] = &["Library/LaunchAgents", "Applications"];
/// the same in the folder the cell works in and those above it up to the repo's top: hooks and MCP servers run outside. All of
/// .claude: a skill or an agent there may have hooks of its own
const PROJECT: [&str; 3] = [".codex", ".claude", ".mcp.json"];

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Fence {
    /// neither read nor written
    shut: Vec<B>,
    /// read only
    still: Vec<B>,
    /// written all the same, in one that is read only
    open: Vec<B>,
    /// commands never run, by their first words
    never: Vec<Vec<B>>,
    /// office.conf's fence.deny lines with nothing there now: shut all the same, said (a slip of the pen?)
    pub(crate) gone: Vec<B>,
    /// other cells' folders whose .git git cannot read: not looked after, said
    pub(crate) unread: Vec<B>,
    /// office.conf says where the repos are, and none of them for this cell's role: said
    pub(crate) idle: bool,
    /// folders not looked through for repos, or not to the end: said
    pub(crate) wide: Vec<B>,
    /// Linux: the commondir of each repo it writes that has none (DOT is not there yet): not shut, GPT could put one
    pub(crate) loose: Vec<PathBuf>,
    /// Linux: what git is not to list: what is read only and not there is an empty file while a command runs, and `git add -A` takes it
    holes: Vec<B>,
    /// Linux: written, all else is read only
    base: Vec<B>,
    /// Linux: where the terminal's core has its socket, in the folder that is shut but for it
    core: Option<PathBuf>,
    /// its role's servers go through kit mcp-gate (#1508): none of the account's own MCP servers, those of fence.mcp neither
    bare: bool,
    /// its role has tool limits
    held: bool,
    /// and nothing but the MCP tools its file names: Codex's own are off
    only: bool,
    /// all but the web's, for a role that may search and open pages
    web: bool,
    /// no sandbox (unboxed)
    off: bool,
}
/// (#1536) the GPT of tab ID, of ROLE, is in no sandbox, as its Claude is: office.conf's fence.open names the role, or has *. Never one
/// whose word is an approval (who wrote a review is known by the sandbox), one with tool limits (kept by it), root's, one with no
/// role, nor one whose file, its tab's own copy too, cannot be read. What it may not read all the same: shut.rs
pub(crate) fn unboxed(sh: &Sh, id: &[u8], role: &[u8]) -> bool {
    let own = || {
        let f = pb(&sh.tab_dir(id).join("agent.md"));
        !p(&f).is_file() || matches!(crate::agents::fm_of(&f), (l, true) if !crate::mcp_gate::limited(&l))
    };
    list(sh, "fence.open").iter().any(|x| x == b"*" || x == role) && !role.is_empty() && role != b"server-root" && !crate::gpt_review::ours(role) && !crate::mcp_gate::held(role) && own()
}

/// `~/x/**` as a folder of HOME's; None: a pattern a sandbox rule cannot say
pub(crate) fn folder(x: &[u8], home: &[u8]) -> Option<B> {
    let x = x.strip_suffix(b"/**").or(x.strip_suffix(b"/*")).unwrap_or(x);
    let full = match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.strip_prefix(b"/").filter(|r| r.starts_with(b"/")).unwrap_or(x).to_vec(), // (Claude's //x: from the root)
    };
    (full.len() > 1 && full.starts_with(b"/") && !full.iter().any(|c| b"*?[]{}\"\\\n".contains(c)) && !full.split(|&c| c == b'/').any(|w| w == b"..")).then_some(full)
}
/// a path of kit's own, or of office.conf's fence.deny (this machine's: names no public list should have): one * in a folder's
/// place is let through (the sandbox takes it, files made later too). All of a folder (x/, x/*, x/**): the folder, as folder()
/// says it, so that the sandbox and give() go by the same words
pub(crate) fn named(x: &[u8], home: &[u8]) -> Option<B> {
    let mut x = x;
    while let Some(r) = [&b"/**"[..], b"/*", b"/"].iter().find_map(|e| x.strip_suffix(*e)) {
        x = r;
    }
    let plain: Vec<&[u8]> = x.split(|&c| c == b'/').map(|w| if w == b"*" { &b"-"[..] } else { w }).collect();
    folder(&plain.join(&b'/'), home)?;
    Some(match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.to_vec(),
    })
}
/// PATH, each * in it as what is there now
fn found(x: &[u8]) -> Vec<B> {
    let Some(i) = x.windows(3).position(|w| w == b"/*/") else {
        let (d, n) = x.split_at(x.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1));
        if !n.contains(&b'*') {
            return if p(x).exists() { vec![x.to_vec()] } else { vec![] };
        }
        let names = crate::nf::read_dir(p(d)).into_iter().flatten().flatten().map(|e| pb(Path::new(&e.file_name())));
        return names.filter(|f| fits(f, n)).map(|f| cat(&[d, &f])).collect();
    };
    let dirs = crate::nf::read_dir(p(&x[..i])).into_iter().flatten().flatten();
    dirs.flat_map(|e| found(&cat(&[&pb(&e.path()), &x[i + 2..]]))).collect()
}
/// NAME is one PAT says, each * in it any letters
pub(crate) fn fits(name: &[u8], pat: &[u8]) -> bool {
    match pat.iter().position(|&c| c == b'*') {
        None => name == pat,
        Some(i) => name.strip_prefix(&pat[..i]).is_some_and(|r| (0..=r.len()).any(|k| fits(&r[k..], &pat[i + 1..]))),
    }
}
fn under(x: &[u8], dirs: &[B]) -> bool {
    dirs.iter().any(|d| x == d.as_slice() || x.strip_prefix(d.as_slice()).is_some_and(|r| r.starts_with(b"/")))
}
fn add(v: &mut Vec<B>, x: B) {
    if !v.contains(&x) {
        v.push(x);
    }
}

/// RULES (Claude's permissions.deny lines) and MORE (folders and files shut as well)
pub(crate) fn of(rules: &[B], home: &[u8], more: &[B]) -> Result<Fence, String> {
    let bad = |r: &[u8]| Err(format!("共用禁止清單的「{}」換成 GPT 後守不住", s(r)));
    let mut f = Fence::default();
    for m in more {
        add(&mut f.shut, m.clone());
    }
    let mut later = Vec::new();
    for r in rules {
        let Some((tool, x)) = r.strip_suffix(b")").and_then(|r| r.iter().position(|&c| c == b'(').map(|i| (&r[..i], &r[i + 1..]))) else { return bad(r) };
        match tool {
            b"Read" | b"Edit" | b"Write" => {
                let Some(d) = folder(x, home) else { return bad(r) };
                add(if tool == b"Read" { &mut f.shut } else { &mut f.still }, d);
            }
            b"Bash" => later.push((r, x)),
            _ => return bad(r),
        }
    }
    for (r, x) in later {
        let x = x.strip_suffix(b":*").unwrap_or(x);
        let w: Vec<B> = crate::awk::words(x).into_iter().map(<[u8]>::to_vec).collect();
        if x.contains(&b'*') || w.iter().any(|w| w.starts_with(b"~") || w.starts_with(b"/")) {
            // (cat ~/.ssh/*: the folder is shut to every program)
            if !w.iter().skip(1).all(|w| folder(w, home).is_some_and(|d| under(&d, &f.shut))) || w.len() < 2 {
                return bad(r);
            }
        } else if w.is_empty() || !x.iter().all(|c| c.is_ascii_alphanumeric() || b" _-./:@=+,".contains(c)) {
            // (the words go into a rules file and a sh script as they are)
            return bad(r);
        } else if !f.never.contains(&w) {
            f.never.push(w);
        }
    }
    let shut = f.shut.clone();
    f.still.retain(|d| !under(d, &shut));
    Ok(f)
}

/// office.conf's KEY, a list with commas (a path may have a blank in it)
pub(crate) fn list(sh: &Sh, key: &str) -> Vec<B> {
    sh.office_get(key).split(|&c| c == b',').map(|x| x.trim_ascii().to_vec()).filter(|x| !x.is_empty()).collect()
}
/// DIR and the folders above it up to the repo's top (the ones Codex reads a .codex of); no repo: DIR
fn project(dir: &Path) -> Vec<&Path> {
    let n = dir.ancestors().position(|d| d.join(".git").exists()).unwrap_or(0);
    dir.ancestors().take(n + 1).collect()
}
/// a folder git takes for a repo by itself: one with a .git, a bare one, or one that says where the rest of it is
fn is_repo(d: &Path) -> bool {
    // (there at all: git takes a HEAD that is a link to nothing, and objects and refs that are files it may run)
    let has = |x: &str| d.join(x).symlink_metadata().is_ok();
    has(".git") || (has("HEAD") && (has("commondir") || (has("objects") && has("refs"))))
}
/// is_repo, less what bwrap leaves in a folder that has none while a command of Codex's runs: an empty .git and HEAD, to shut
/// them over (/dev/null, seen from in there), or an empty folder; they stay when it was killed. No git takes an empty one, and both are
/// shut all the same
fn holds_repo(d: &Path) -> bool {
    let none = |x: &str| d.join(x).symlink_metadata().map_or(true, |m| if m.is_dir() { crate::nf::read_dir(d.join(x)).is_ok_and(|mut l| l.next().is_none()) } else { !m.is_symlink() && m.len() == 0 });
    is_repo(d) && !(none(".git") && none("HEAD"))
}
/// what a command of Codex's leaves in DIR, a cell's own folder, when it is killed: bwrap makes each of these to shut it over, empty,
/// and nothing takes it away again. An empty .codex alone has the next Codex ask whether the folder is trusted. Taken away before one
/// is opened here; not while a sandbox has it shut: taken from under that one, it is shut no more
pub(crate) fn sweep(dir: &Path) {
    if LINUX {
        swept(dir, &|x| shut_now(x));
    }
}
fn swept(dir: &Path, held: &dyn Fn(&Path) -> bool) {
    // (a mount is listed by where it really is: by a link to it, one in use would not be found)
    let Ok(dir) = std::fs::canonicalize(dir) else { return };
    for x in [".git", "HEAD", ".codex", ".agents", ".claude", ".aws", ".mcp.json"].map(|x| dir.join(x)) {
        let Ok(m) = x.symlink_metadata() else { continue };
        // (a folder with something in it is not removed by this)
        if m.is_dir() && crate::nf::read_dir(&x).is_ok_and(|mut l| l.next().is_none()) && !held(&x) {
            let _ = crate::nf::remove_dir(&x);
        } else if m.is_file() && m.len() == 0 && !held(&x) {
            let _ = crate::nf::remove_file(&x);
        }
    }
}
/// a program here sees something put over X; one of them that cannot be asked: as if it did
fn shut_now(x: &Path) -> bool {
    let l = crate::nf::read_dir("/proc").into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.file_name().is_some_and(|n| n.as_encoded_bytes()[0].is_ascii_digit()));
    l.map(|d| crate::nf::read(d.join("mountinfo"))).any(|r| r.map_or_else(|e| e.kind() == std::io::ErrorKind::PermissionDenied, |l| mounted(&l, x)))
}
/// X is a place something is mounted on in L, a mountinfo: its fifth word, a blank in it written \\040
fn mounted(l: &[u8], x: &Path) -> bool {
    let x: B = pb(x).iter().flat_map(|&c| if matches!(c, b' ' | b'\t' | b'\n' | b'\\') { format!("\\{c:03o}").into_bytes() } else { vec![c] }).collect();
    lines(l).any(|l| l.split(|&c| c == b' ').nth(4) == Some(&x[..]))
}
/// the repo D is in
fn repo_of(d: &Path) -> Option<&Path> {
    d.ancestors().find(|d| holds_repo(d))
}
/// how far down a folder is looked through for repos: a git run anywhere in it takes the nearest
const DEEP: usize = 12;
/// the repos in DIR, itself left out, down to DEEP folders below it (a cell works in one of its folder's worktrees, not in the
/// folder): no link followed, those to a folder, or to nothing yet, in L, nothing looked for in what a build makes. false: too many folders to say it has
/// seen them all
fn repos(dir: &Path, seen: &mut usize, deep: usize, v: &mut Vec<PathBuf>, links: &mut Vec<PathBuf>) -> bool {
    *seen += 1;
    if *seen > 200_000 {
        return false;
    }
    let l: Vec<_> = crate::nf::read_dir(dir).into_iter().flatten().flatten().collect();
    links.extend(l.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_symlink())).map(|e| e.path()).filter(|x| x.metadata().map_or(true, |m| m.is_dir())));
    let l = l.into_iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    for d in l.filter(|e| !unseen(&e.file_name())).map(|e| e.path()) {
        if is_repo(&d) {
            v.push(d.clone());
        }
        // (a bare one is looked through too: git run further in takes the one there)
        if deep > 1 && !repos(&d, seen, deep - 1, v, links) {
            return false;
        }
    }
    true
}
/// a folder of this name is not looked in: a git's own, or what a build makes
fn unseen(n: &std::ffi::OsStr) -> bool {
    [".git", "node_modules", "target", ".build", "Pods"].iter().any(|x| n == *x)
}
/// D is among what was looked through from TOP
fn seen_in(top: &Path, d: &Path) -> bool {
    d.strip_prefix(top).is_ok_and(|r| r.components().count() < DEEP && r.components().all(|c| matches!(c, std::path::Component::Normal(n) if !unseen(n))))
}
/// what makes D a repo: its .git, or the HEAD of a bare one
fn makes(d: &Path) -> PathBuf {
    let g = d.join(".git");
    if g.symlink_metadata().is_ok() { g } else { d.join("HEAD") }
}
/// D a worktree: where its repo keeps it, and that repo's own folder. As its files say, no git run; only the line ends off, as git
/// has it: a blank there is part of the name, of another folder
pub(crate) fn tree(d: &Path) -> Option<(PathBuf, PathBuf)> {
    let end = |x: &[u8]| x[..x.iter().rposition(|c| !b"\r\n".contains(c)).map_or(0, |i| i + 1)].to_vec();
    let g = crate::nf::read(d.join(".git")).ok()?;
    let g = d.join(p(&end(g.strip_prefix(b"gitdir: ")?)));
    let c = crate::nf::read(g.join("commondir")).ok()?;
    let c = std::fs::canonicalize(g.join(p(&end(&c)))).ok()?;
    Some((g, c))
}
/// the folder the repo D is of keeps its settings in
fn common(d: &Path) -> Option<PathBuf> {
    let g = makes(d);
    tree(d).map(|t| t.1).or_else(|| std::fs::canonicalize(if g.ends_with("HEAD") { d } else { &g }).ok())
}
/// where a tool in the sandbox keeps what it would in HOME (Linux): in the cell's own folder of kit's
pub(crate) const CACHE: &str = "cache";
/// where GPT's own builds keep what they fetch and make, in D, the cell's CACHE: a crate or a jar it changed is not built into what
/// another cell here makes, and a gradle that stays there runs in its sandbox. Android's: the debug key an app is signed with here
pub(crate) fn builds(d: &Path) -> [(&'static str, PathBuf); 3] {
    [("CARGO_HOME", d.join("cargo")), ("GRADLE_USER_HOME", d.join("gradle")), ("ANDROID_USER_HOME", d.join("android"))]
}
/// under HOME, how to reach a build program that stays and is in no sandbox (gradle's: its port and the word it goes by, enough to
/// have it run a build of GPT's): not read
const STAYS: &[&str] = &["~/.gradle/daemon", "~/Library/Application Support/kotlin/daemon", "~/.kotlin/daemon"];
/// what a Claude here keeps out of its settings: where its other cells and what runs them in the background are talked to, by who has
/// the key (not read, nor the names of the sockets listed: a file's rule stops no connection), and what it runs again itself in /tmp,
/// a git's settings and scripts (read only). By this account's number; Linux: what is not there cannot be named, so it is made, empty,
/// as Claude makes it (GPT would else be first), but for the folder only some versions have
fn claudes(claude: &Path) -> (Vec<B>, Vec<B>) {
    let own = |n: &str, make: bool| {
        let d = PathBuf::from(format!("/tmp/{n}"));
        if LINUX && make {
            #[cfg(unix)]
            let _ = std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&d);
        }
        (!LINUX || d.symlink_metadata().is_ok()).then(|| pb(&d))
    };
    let shut = ["daemon", "sessions", "daemon.log"].iter().map(|x| pb(&claude.join(x)));
    let (a, b, c) = (format!("cc-daemon-{}", uid()), format!("claude-{}", uid()), format!("claude-host-{}", uid()));
    (shut.chain(own(&a, true)).chain(own("cc-socks", false)).collect(), own(&b, true).into_iter().chain(own(&c, false)).collect())
}
/// what git reads for its own settings in tab ID while GPT is there (GIT_CONFIG_GLOBAL): not a file of the repo's, GPT writes there
/// and kit would follow a link it left. Not GIT_CONFIG_COUNT: Codex may take a name with KEY in it out of what a command is given
pub(crate) fn git_own(sh: &Sh, id: &[u8]) -> PathBuf {
    sh.conf.join("ctx/gpt-git").join(p(id))
}
/// what COMMON's commondir says while GPT is in the tab, on Linux: here. None would let GPT say where the settings are read from, and
/// bubblewrap holds the place of a file that is not there with an empty one, which no git goes on from
const DOT: &[u8] = b".\n";
/// D a worktree whose HEAD, index and log are all two days old: where its repo keeps it
fn left(d: &Path) -> Option<PathBuf> {
    let g = tree(d)?.0;
    let old = |f: &str| g.join(f).metadata().and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 2 * 86400));
    (old("HEAD") && old("index") && (old("logs/HEAD") || !g.join("logs/HEAD").exists())).then_some(g)
}
/// git A in TOP, none of the caller's own settings; None: it failed. (A status also needs --ignore-submodules=dirty: in a repo
/// inside this one it runs the filters that one's settings name, and no -c shuts those)
pub(crate) fn git_in(top: &Path, a: &[&str]) -> Option<B> {
    let mut c = Command::new("git");
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT", "GIT_INDEX_FILE"] {
        c.env_remove(k);
    }
    c.env("GIT_OPTIONAL_LOCKS", "0").arg("-C").arg(top).args(["-c", "core.fsmonitor=false"]).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout)
}
/// what TOP's settings have git run by itself, out of the folders GPT writes (MINE): Err, the setting. A worktree it makes there and
/// that stays is a folder like any other, and what is found from where git runs is what it wrote in it. Else the programs named
/// whole, below HOME. (A hook's own words are not read: one in .git/hooks may still start something in the folder)
fn runs(top: &Path, mine: &[PathBuf], home: &Path) -> Result<Vec<PathBuf>, String> {
    let (l, mut v) = (git_in(top, &["config", "--list", "-z"]).unwrap_or_default(), Vec::new());
    // (as git writes it: whole, from HOME, or found from where it runs)
    let whole = |w: &str| ["~/", "$HOME/"].iter().find_map(|h| w.strip_prefix(h)).map(|x| home.join(x)).or_else(|| w.starts_with('/').then(|| w.into()));
    let mut ok = |w: &str| {
        let Some(f) = whole(w) else { return false };
        let at = real(&f).unwrap_or_else(|| f.clone());
        if f.components().any(|c| c == std::path::Component::ParentDir) || mine.iter().any(|m| f.starts_with(m) || at.starts_with(real(m).unwrap_or_else(|| m.clone()))) {
            return false;
        }
        if f.starts_with(home) {
            v.push(f);
        }
        true
    };
    for x in l.split(|&c| c == 0) {
        let x = s(x);
        let (k, val) = x.split_once('\n').unwrap_or((&x, ""));
        let is = match (k.split('.').next().unwrap_or(""), k.rsplit('.').next().unwrap_or("")) {
            ("core", "hookspath") => val.is_empty() || val.starts_with("%(prefix)/") || ok(val),
            ("core", "fsmonitor" | "sshcommand" | "pager" | "editor" | "askpass") | ("sequence", "editor") | ("gpg", "program") | ("credential", "helper") | ("pager", _) | ("interactive", "difffilter") | ("filter", "clean" | "smudge" | "process") | ("diff", "command" | "textconv" | "external") | ("merge", "driver") => {
                let mut run = false; // (the last word was a program that is given another to run: by name it is looked for right here)
                !val.replace("$HOME/", "").contains(['$', '`']) && val.split(|c: char| c.is_whitespace() || "\"';|&()<>=".contains(c)).map(|w| w.trim_start_matches('!')).filter(|w| !w.is_empty()).all(|w| {
                    if w.starts_with('-') && !w.contains('/') {
                        return true;
                    }
                    let n = w.rsplit('/').next().unwrap_or(w);
                    let by = std::mem::replace(&mut run, ["sh", "env", "npx", "npm", "pnpm", "yarn", "make", "just", "cargo", "exec", "xargs", "command", "nice", "time", "osascript"].contains(&n) || ["bash", "zsh", "dash", "ksh", "fish", "node", "python", "ruby", "perl", "php", "lua", "deno", "bun", "tsx"].iter().any(|r| n.starts_with(r)));
                    if by || w.contains('/') || w.starts_with('.') { ok(w) } else { true }
                })
            }
            _ => true,
        };
        if !is {
            return Err(format!("{} 的 git 設定 {k}={} 會跑這個資料夾裡的程式，換過去的 GPT 改得到，不換", top.display(), val.chars().take(120).collect::<String>()));
        }
    }
    Ok(v)
}
/// the folders in TOP's index that are repos of their own: git status goes into each and runs what its settings name. Not one
/// with a link on the way: git does not follow it, and its .git may be another repo's. Err: one that is not under TOP (..),
/// which only an index written by hand has, and git status goes there too. None: git cannot read the index
fn inner(top: &Path) -> Option<Result<Vec<PathBuf>, PathBuf>> {
    use std::path::Component::Normal;
    let l = git_in(top, &["ls-files", "-s", "-z"])?;
    let mut v = Vec::new();
    for x in l.split(|&c| c == 0).filter(|x| x.starts_with(b"160000 ")) {
        let x = p(&x[x.iter().position(|&c| c == b'\t')? + 1..]).to_path_buf();
        if !x.components().all(|c| matches!(c, Normal(_))) {
            return Some(Err(x));
        }
        if !x.ancestors().any(|a| !a.as_os_str().is_empty() && top.join(a).is_symlink()) {
            v.push(top.join(x));
        }
    }
    Some(Ok(v))
}
/// what was in the folders tab ID's GPT can write when it went there: kept where it cannot write (here()). NUL after each:
/// "=" a folder looked through, "?" one not seen whole, "!" a repo whose index git cannot read, "@" a repo's own folder, "+" a
/// commondir put there, "&" a link to a folder (goes()), else what makes one a repo (makes())
fn inner_file(sh: &Sh, id: &[u8]) -> PathBuf {
    sh.conf.join("ctx/gpt-inner").join(p(id))
}
pub(crate) fn forget(sh: &Sh, id: &[u8]) {
    let g = git_own(sh, id);
    let _ = ["config", "ignore"].iter().try_for_each(|x| crate::nf::remove_file(g.join(x))).and_then(|_| crate::nf::remove_dir(&g));
    let _ = crate::nf::remove_file(inner_file(sh, id));
}
/// F of each of L, some at once
fn each<T: Send>(l: &[PathBuf], f: impl Fn(&Path) -> T + Sync) -> Vec<T> {
    let (n, f) = (l.len().div_ceil(8).max(1), &f);
    std::thread::scope(|t| {
        let v: Vec<_> = l.chunks(n).map(|c| t.spawn(move || c.iter().map(|d| f(d)).collect::<Vec<T>>())).collect();
        v.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}
/// the folders GPT writes in as ROLE in DIR: the repo DIR is in, else DIR, and office.conf's fence.work of that role
pub(crate) fn writes(sh: &Sh, role: &[u8], dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut v = works(sh, role)?.1;
    v.push(repo_of(dir).unwrap_or(dir).to_path_buf());
    v.push(dir.to_path_buf());
    v.retain(|d| d.is_dir());
    v.sort();
    v.dedup();
    Ok(v)
}
/// every folder a cell of this machine writes in once it is GPT's (every cell counts: any may be one next), kit's own notes and the
/// places for passing things among them, as they really are: what a program outside the sandbox is started from is in none
pub(crate) fn gpt_writes(sh: &Sh) -> Vec<PathBuf> {
    let home = crate::run::home();
    let mut v = vec![sh.conf.clone(), crate::rest::codex_home(), crate::os::tmp()];
    // (/tmp whatever TMPDIR says; a home in it, as a test's is, would leave no place that is not)
    v.extend((!std::fs::canonicalize(p(&home)).is_ok_and(|h| h.starts_with("/tmp"))).then(|| "/tmp".into()));
    // (a Mac's own of this account, whatever TMPDIR says; the same of a home in it)
    v.extend(cfg!(target_os = "macos").then(own_tmp).flatten().filter(|d| real(d).is_none_or(|d| !real(&p(&home)).is_some_and(|h| h.starts_with(d)))));
    for t in crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten() {
        // (tab.tsv is the cell's to write: the folder its mark says as well)
        let dirs = [p(&sh.tab_get(&pb(Path::new(&t.file_name())), b"dir")).to_path_buf(), crate::swap::mark(&t.path()).map(|m| m.dir.into()).unwrap_or_default()];
        for d in dirs.iter().filter(|d| d.is_absolute()) {
            let top = repo_of(d).unwrap_or(d);
            v.extend([d.clone(), top.to_path_buf()]);
            v.extend(tree(top).map(|(own, common)| [own, common]).into_iter().flatten()); // (a worktree's: in another repo's .git)
        }
    }
    let c = crate::nf::read(sh.conf.join("office.conf")).unwrap_or_default();
    let w = lines(&c).filter(|l| l.trim_ascii().starts_with(b"fence.work.")).filter_map(|l| l.iter().position(|&c| c == b'=').map(|i| &l[i + 1..]));
    v.extend(w.flat_map(|w| w.split(|&c| c == b',')).filter_map(|x| named(x.trim_ascii(), &home)).map(|x| p(&x).to_path_buf()));
    v.into_iter().filter_map(|d| std::fs::canonicalize(d).ok()).collect()
}
/// every repo in TOP, itself too, and whether all of it was looked through (HOME, or above it, is not)
fn all_in(top: &Path) -> (Vec<PathBuf>, bool) {
    let (v, _, whole) = look_in(top);
    (v, whole)
}
/// (and the links in it to a folder)
fn look_in(top: &Path) -> (Vec<PathBuf>, Vec<PathBuf>, bool) {
    let (mut v, mut l) = (if holds_repo(top) { vec![top.to_path_buf()] } else { vec![] }, vec![]);
    let whole = !p(&crate::run::home()).starts_with(top) && repos(top, &mut 0, DEEP, &mut v, &mut l);
    (v, l, whole)
}
/// link L and where it goes, as kept: another place it is made to go to is another link
fn goes(l: &Path) -> B {
    cat(&[&pb(l), b"\n", &std::fs::canonicalize(l).map(|t| pb(&t)).unwrap_or_default()])
}
pub(crate) fn keep_inner(sh: &Sh, id: &[u8], role: &[u8], dir: &Path) -> Result<(), String> {
    let f = inner_file(sh, id);
    let put = |l: &[PathBuf]| l.iter().filter(|f| f.symlink_metadata().is_err()).try_for_each(|f| crate::nf::write(f, DOT)).map_err(|e| format!("放不了 commondir：{e}"));
    if let Ok(l) = crate::nf::read(&f) {
        // (not gone over since the last time: what came then is not there from before)
        return put(&l.split(|&c| c == 0).filter_map(|x| x.strip_prefix(b"+")).map(|x| p(x).to_path_buf()).filter(|f| f.parent().is_some_and(Path::is_dir)).collect::<Vec<_>>());
    }
    let own = repo_of(dir);
    let (mut l, mut all): (Vec<B>, Vec<PathBuf>) = Default::default();
    for (d, (v, links, whole)) in writes(sh, role, dir)?.iter().map(|d| (d, look_in(d))) {
        add(&mut l, cat(&[if whole { b"=" } else { b"?" }, &pb(d)]));
        links.iter().for_each(|x| add(&mut l, cat(&[b"&", &goes(x)])));
        all.extend(v);
    }
    all.sort();
    all.dedup();
    for (d, i) in all.iter().zip(each(&all, inner)) {
        match i {
            Some(Ok(i)) => i.iter().filter(|d| is_repo(d)).for_each(|d| add(&mut l, pb(&makes(d)))),
            _ if own == Some(d) && !makes(d).ends_with("HEAD") => return Err("看不懂它的 index".into()),
            _ => add(&mut l, cat(&[b"!", &pb(d)])),
        }
        add(&mut l, pb(&makes(d)));
        common(d).into_iter().for_each(|c| add(&mut l, cat(&[b"@", &pb(&c)])));
    }
    let dots: Vec<PathBuf> = l.iter().filter(|_| LINUX).filter_map(|x| x.strip_prefix(b"@")).map(|c| p(c).join("commondir")).filter(|f| f.parent().is_some_and(Path::is_dir) && (f.symlink_metadata().is_err() || crate::nf::read(f).is_ok_and(|d| d == DOT))).collect();
    dots.iter().for_each(|f| add(&mut l, cat(&[b"+", &pb(f)])));
    let l = l.iter().flat_map(|x| cat(&[x, b"\0"])).collect::<B>();
    crate::nf::create_dir_all(f.parent().unwrap_or(&f)).and_then(|_| crate::nf::write(f, l)).map_err(|e| e.to_string())?;
    // (the list first: what is made here is taken away by it)
    put(&dots)
}
/// G renamed beside itself, nothing deleted; what was done, said
fn aside(g: &Path) -> Result<String, String> {
    let n = g.file_name().unwrap_or_default().to_string_lossy();
    let to = (0..).map(|i| g.with_file_name(if i == 0 { format!("{n}.from-gpt") } else { format!("{n}.from-gpt-{i}") })).find(|t| t.symlink_metadata().is_err()).unwrap_or_default();
    match crate::nf::rename(g, &to) {
        // (a .git by another name is a bare repo to a git run in it)
        Ok(()) if n != "HEAD" && !to.is_symlink() && is_repo(&to) => {
            let in_ = aside(&makes(&to))?;
            Ok(format!("{} 改名成 {}，裡面 {in_}", g.display(), to.display()))
        }
        Ok(()) => Ok(format!("{} 改名成 {}", g.display(), to.display())),
        Err(e) => Err(format!("{} 改不了名（{e}）：先不要在這個 repo 跑 git", g.display())),
    }
}
/// (#1504) what the GPT of tab ID left running is ended, before a repo is looked for or Claude is there: on a Mac its programs
/// outlive it (on Linux they end with their bwrap), and one could make a repo after that. Known by the tab's own cache, which no
/// other sandbox may write but one that may write in the tab's folder too: the system's own have all of a temporary place. Err:
/// those still there, or not known
#[cfg(target_os = "macos")]
pub(crate) fn end_left(sh: &Sh, id: &[u8]) -> Result<Vec<String>, String> {
    let (d, c) = (sh.tab_dir(id), sh.tab_dir(id).join(CACHE));
    if c.is_dir() {
        return end_in(&c, &d);
    }
    // (no cache and no list: no GPT was in this tab)
    if !inner_file(sh, id).exists() {
        return Ok(Vec::new());
    }
    // (a tab taken away: its folders are made to ask about, and not left)
    let had = d.is_dir();
    crate::nf::create_dir_all(&c).map_err(|e| format!("{}：{e}，不知道 GPT 有沒有留下程式", c.display()))?;
    let r = end_in(&c, &d);
    let _ = crate::nf::remove_dir(&c);
    if !had {
        let _ = crate::nf::remove_dir(&d);
    }
    r
}
#[cfg(target_os = "macos")]
fn end_in(open: &Path, shut: &Path) -> Result<Vec<String>, String> {
    let mut was: Vec<String> = Vec::new();
    for n in 0..40 {
        let l = crate::ps_mac::boxed(open, shut)?;
        if l.is_empty() {
            return Ok(was);
        }
        for (pid, name) in &l {
            let x = format!("{name}（{pid}）");
            if !was.contains(&x) {
                was.push(x);
            }
            // (new ones may come while the first end: those at the TERM too, all of them killed from the second second on)
            if n == 0 || n >= 10 {
                crate::relaunch::kill(*pid, if n < 10 { 15 } else { 9 });
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let l = crate::ps_mac::boxed(open, shut)?;
    if l.is_empty() { Ok(was) } else { Err(format!("GPT 開的程式結束不了：{}", l.iter().map(|(p, n)| format!("{n}（{p}）")).collect::<Vec<_>>().join("、"))) }
}
/// the GPT of tab ID, process PID, has a program running in its sandbox now: a shell it left at work. Still under it: what went
/// off by itself (adb's server, kit's timer for a card's time: wait) is there for hours, and is not waited for
#[cfg(target_os = "macos")]
pub(crate) fn at_work(sh: &Sh, id: &[u8], pid: &[u8]) -> bool {
    shell_under(pid) || under_it(&sh.tab_dir(id).join(CACHE), &sh.tab_dir(id), s(pid).parse().unwrap_or(0))
}
#[cfg(target_os = "macos")]
fn under_it(open: &Path, shut: &Path, top: i64) -> bool {
    let its = |p: i32| std::iter::successors(Some(i64::from(p)), |&x| crate::relaunch::parent(x).filter(|&x| x > 1)).take(20).any(|x| x == top);
    crate::ps_mac::boxed(open, shut).is_ok_and(|l| l.iter().any(|x| its(x.0)))
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn at_work(_: &Sh, _: &[u8], pid: &[u8]) -> bool {
    shell_under(pid) || crate::relaunch::under(s(pid).parse().unwrap_or(0)).is_some_and(|l| l.iter().any(|k| k.contains("bwrap")))
}
/// (one in no sandbox) a command of its: a shell with -c under it. Its MCP servers and kit's hooks are none
fn shell_under(pid: &[u8]) -> bool {
    crate::relaunch::under(s(pid).parse().unwrap_or(0)).is_some_and(|l| l.iter().any(|k| is_shell_c(k)))
}
fn is_shell_c(k: &str) -> bool {
    let mut w = k.split(' ');
    matches!(w.next().and_then(|x| x.rsplit('/').next()), Some("zsh" | "bash" | "sh")) && w.next().is_some_and(|x| x.starts_with('-') && !x.starts_with("--") && x.ends_with('c'))
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn end_left(_: &Sh, _: &[u8]) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}
/// before the Claude of tab ID is back: what makes a repo of each one GPT added where it writes put aside, and named. In a git's
/// index or not: git takes the first .git up from where it is run. A worktree of a repo that was there stays, and is named: its
/// settings are that repo's. What GPT can write says nothing of whether to (kit's list alone: there from "go" until this is done)
pub(crate) fn drop_inner(sh: &Sh, id: &[u8]) -> Vec<String> {
    let f = inner_file(sh, id);
    let Ok(l) = crate::nf::read(&f) else { return vec![] };
    let l: Vec<&[u8]> = l.split(|&c| c == 0).filter(|x| !x.is_empty()).collect();
    let of = |k: &[u8]| l.iter().filter_map(|x| x.strip_prefix(k)).map(|x| p(x).to_path_buf()).collect::<Vec<PathBuf>>();
    let (tops, part, repo, blind) = (of(b"="), of(b"?"), of(b"@"), of(b"!"));
    let was: std::collections::HashSet<PathBuf> = l.iter().filter(|x| x.starts_with(b"/")).map(|x| p(x).to_path_buf()).collect();
    let had_: std::collections::HashSet<&[u8]> = l.iter().filter_map(|x| x.strip_prefix(b"&")).collect();
    let (mut said, bad, moved) = (Vec::new(), std::cell::Cell::new(false), std::cell::Cell::new(0));
    let kept = std::cell::RefCell::new(Vec::<PathBuf>::new());
    let look = |g: PathBuf, sure: bool, said: &mut Vec<String>| {
        let d = g.parent().unwrap_or(&g);
        if was.contains(g.as_path()) || !is_repo(d) {
            return;
        }
        if tree(d).is_some_and(|(t, c)| repo.contains(&c) && std::fs::canonicalize(&t).is_ok_and(|t| t.parent() == Some(&c.join("worktrees"))) && t.join("config.worktree").symlink_metadata().is_err()) {
            if !kept.borrow().iter().any(|k| k == d) {
                said.push(format!("{} 是另外開的工作樹，沒有動", d.display()));
                kept.borrow_mut().push(d.to_path_buf());
            }
        } else if !sure {
            said.push(format!("{} 可能是另外開的 repo（這個資料夾太大，換過去時沒有全部看過），沒有動：先看過它的設定再在那裡跑 git", d.display()));
        } else {
            let r = aside(&g);
            bad.set(bad.get() || r.is_err());
            moved.set(moved.get() + usize::from(r.is_ok()));
            said.push(r.unwrap_or_else(|e| e));
        }
    };
    let real_tops: Vec<PathBuf> = tops.iter().filter_map(|t| real(t)).collect();
    for (d, sure) in tops.iter().map(|d| (d, true)).chain(part.iter().map(|d| (d, false))) {
        // (again after one was renamed: what is in it is a folder like any other now)
        let mut n = 0;
        let (links, whole) = loop {
            let was_moved = moved.get();
            let (v, links, whole) = look_in(d);
            v.iter().for_each(|d| look(makes(d), sure, &mut said));
            if moved.get() == was_moved || !sure {
                break (links, whole);
            }
            n += 1;
            if n > 2 * DEEP {
                // (each round is one folder further in at most: something still makes them)
                said.push(format!("{} 裡一直有新的 repo 冒出來（還有程式在寫？），先不要在這裡跑 git", d.display()));
                bad.set(true);
                break (links, whole);
            }
        };
        // (a link of its own out of what was looked through: git run there goes by what is there, or above, or one it makes later.
        // Where it goes cannot be told: out)
        for x in links.iter().filter(|x| !had_.contains(&goes(x)[..])) {
            let at = std::fs::read_link(x).map(|t| x.parent().unwrap_or(x).join(t)).unwrap_or_default();
            let to = real(&at);
            if to.as_ref().is_some_and(|to| real_tops.iter().any(|t| seen_in(t, to))) {
                continue;
            }
            let to = to.unwrap_or(at);
            // (what a build looks for by that name is not taken from it)
            let built = x.file_name().is_some_and(|n| ["node_modules", "target", ".build", "Pods"].iter().any(|b| n == *b));
            let what = format!("（連到沒有看過的 {}）", to.display());
            said.push(if !sure || built {
                format!("{} 是 GPT 開的連結{what}，沒有動：先看過那裡有沒有別的 repo 再進去跑 git", x.display())
            } else {
                let a = aside(x);
                bad.set(bad.get() || a.is_err());
                format!("{}{what}", a.unwrap_or_else(|e| e))
            });
        }
        if !whole {
            said.push(format!("{} 是家目錄或資料夾太多，沒有全部看過：在這段時間多出來的資料夾先不要跑 git", d.display()));
        }
    }
    // (then those in the index of one that was there, or of a worktree that stays: wherever they are)
    let mut had: Vec<PathBuf> = was.iter().filter(|g| g.symlink_metadata().is_ok()).filter_map(|g| g.parent()).filter(|d| !blind.iter().any(|x| x == d)).map(Path::to_path_buf).collect();
    had.sort();
    let mut got: Vec<_> = had.iter().cloned().zip(each(&had, inner)).collect();
    let mut n = 0;
    loop {
        if got.is_empty() {
            let more = kept.borrow()[n..].to_vec();
            n += more.len();
            got = more.iter().cloned().zip(each(&more, inner)).collect();
        }
        if got.is_empty() {
            break;
        }
        let (t, mut i) = got.remove(0);
        if let Some(Err(x)) = &i {
            // (that index is none of git's making: made again from the last commit, the files as they are)
            said.push(format!("{} 的 index 裡有一條指到外面（{}）", t.display(), x.display()));
            let x = git_in(&t, &["rev-parse", "--path-format=absolute", "--git-path", "index"]).and_then(|o| Some(p(lines(&o).next()?).to_path_buf()));
            said.push(x.map_or_else(|| "找不到它的 index 檔：先不要在這個 repo 跑 git".into(), |x| aside(&x).unwrap_or_else(|e| e)));
            git_in(&t, &["-c", "core.hooksPath=/dev/null", "reset", "-q"]);
            i = inner(&t);
        }
        match i {
            Some(Ok(i)) => i.iter().for_each(|d| look(makes(d), true, &mut said)),
            _ => {
                said.push(format!("看不了 {} 的 index：先不要在這裡跑 git status", t.display()));
                bad.set(true); // (the list stays: looked at again next time)
            }
        }
    }
    // (another cell where GPT is, in the same repo: it stays for that one, whose own list has it too)
    let others: Vec<B> = crate::nf::read_dir(f.parent().unwrap_or(&f)).into_iter().flatten().flatten().map(|e| e.path()).filter(|x| *x != f).filter_map(|x| crate::nf::read(x).ok()).collect();
    let theirs = |x: &Path| others.iter().any(|o| o.split(|&c| c == 0).any(|l| l.strip_prefix(b"+").is_some_and(|l| l == pb(x))));
    for x in of(b"+") {
        if !theirs(&x) && crate::nf::read(&x).is_ok_and(|d| d == DOT) {
            let _ = crate::nf::remove_file(x);
        }
    }
    if !bad.get() {
        let _ = crate::nf::remove_file(f);
    }
    // (looked at again after one was renamed: said once)
    let mut had = std::collections::HashSet::new();
    said.retain(|x| had.insert(x.clone()));
    said
}
/// what git runs a program from, for the repo DIR is in: its hooks and settings (core.fsmonitor, an alias, a filter), where a
/// worktree says its repo is, and each file its settings are read from. The Claude that comes back runs git in no sandbox. Read
/// only: commit, checkout -b, stash, rebase and worktree add write none of these (12/30, tried). And no repo of its own making nearer
/// than that one, or where there is none: git takes the first folder up with a .git, or with HEAD, objects and refs in it. A .git
/// git cannot read: Err
fn git(dir: &Path) -> Result<Vec<B>, String> {
    let near = |n: usize| dir.ancestors().take(n).flat_map(|d| [d.join(".git"), d.join("HEAD")]).collect::<Vec<PathBuf>>();
    let n = dir.ancestors().position(holds_repo);
    let Some((n, top)) = n.and_then(|n| Some((n, dir.ancestors().nth(n)?))) else { return Ok(near(usize::MAX).iter().map(|x| pb(x)).collect()) };
    let bad = || format!("看不懂這個資料夾的 .git，不換：{}", top.display());
    let ask = |a: &[&str]| git_in(top, a);
    let d = ask(&["rev-parse", "--path-format=absolute", "--git-common-dir", "--git-dir"]).ok_or_else(bad)?;
    let d: Vec<PathBuf> = lines(&d).map(|l| p(l).to_path_buf()).collect();
    let [common, own] = &d[..] else { return Err(bad()) };
    let mut v = near(n);
    v.extend(["hooks", "config", "modules", "commondir"].map(|x| common.join(x)));
    // (config.worktree: git reads it only when the repo's settings say so, and those are shut. gitdir: no program is run from it)
    let each: &[&str] = if ask(&["config", "--get", "extensions.worktreeConfig"]).is_some() { &["commondir", "config.worktree"] } else { &["commondir"] };
    let trees = crate::nf::read_dir(common.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path());
    v.extend(trees.chain([own.clone()]).filter(|t| t != common).flat_map(|t| each.iter().map(move |x| t.join(x))));
    // (a worktree's submodules are its own)
    let trees = crate::nf::read_dir(common.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path().join("modules"));
    v.extend(trees.chain([own.join("modules")]).filter(|m| m.is_dir()));
    if each.len() > 1 {
        v.push(common.join("config.worktree"));
    }
    v.extend(inner(top).and_then(Result::ok).ok_or_else(bad)?.into_iter().map(|d| d.join(".git")));
    if top.join(".git").is_file() {
        v.push(top.join(".git"));
    }
    // ("file:PATH" NUL "key\nvalue" NUL, each; a path that is not whole is from where git ran)
    let l = ask(&["config", "--list", "--show-origin", "-z"]).ok_or_else(bad)?;
    v.extend(l.split(|&c| c == 0).step_by(2).filter_map(|x| x.strip_prefix(b"file:")).map(|x| top.join(p(x))));
    if let Some(h) = ask(&["config", "--type=path", "--get", "core.hooksPath"]) {
        v.push(top.join(p(h.strip_suffix(b"\n").unwrap_or(&h))));
    }
    let mut o = Vec::new();
    for x in v {
        add(&mut o, pb(&x));
    }
    Ok(o)
}
/// the App loads a mod again as its files change, outside the sandbox, and MODS holds links: the folders they stand for, read
/// only, but not those of the repo DIR is in (the cell's own work); and the pages cells show beside themselves (agent-page's
/// .pages), written all the same
fn mods(mods: &Path, dir: &Path) -> (Vec<B>, Vec<B>) {
    let own = project(dir).pop().filter(|d| d.join(".git").exists()).and_then(|d| std::fs::canonicalize(d).ok());
    let real = crate::nf::read_dir(mods).into_iter().flatten().flatten().filter_map(|e| std::fs::canonicalize(e.path()).ok());
    let mut still: Vec<PathBuf> = real.filter(|r| !r.starts_with(mods) && !own.as_ref().is_some_and(|o| r.starts_with(o))).collect();
    still.sort();
    let pages = still.iter().map(|r| r.join(".pages")).filter(|d| d.is_dir()).map(|d: PathBuf| pb(&d)).collect();
    (still.iter().map(|r| pb(r)).collect(), pages)
}
/// where the links in folder D (or D itself, a link) go
fn links(d: &Path) -> Vec<PathBuf> {
    let inside = crate::nf::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
    inside.chain([d.to_path_buf()]).filter(|x| x.is_symlink()).filter_map(|x| std::fs::canonicalize(x).ok()).collect()
}
/// what launchd, systemd or cron starts by itself for this account that is under HOME: programs and the scripts they are given
fn timed(home: &Path) -> Vec<PathBuf> {
    let read = |d: &str, ext: &str| -> Vec<(PathBuf, B)> {
        let files = crate::nf::read_dir(home.join(d)).into_iter().flatten().flatten().map(|e| e.path());
        files.filter(|f| f.extension().is_some_and(|e| e == ext)).filter_map(|f| crate::nf::read(&f).ok().map(|d| (f, d))).collect()
    };
    let out = |c: &mut Command| c.stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
    let mut words: Vec<B> = Vec::new();
    for (f, d) in read("Library/LaunchAgents", "plist") {
        words.extend(plist(&if d.starts_with(b"bplist") { out(Command::new("plutil").args(["-convert", "xml1", "-o", "-"]).arg(f)) } else { d }));
    }
    for (_, d) in read(".config/systemd/user", "service") {
        words.extend(lines(&d).filter(|l| l.starts_with(b"Exec")).filter_map(|l| Some(l[l.iter().position(|&c| c == b'=')? + 1..].to_vec())));
    }
    if cfg!(unix) {
        words.extend(lines(&out(Command::new("crontab").arg("-l"))).filter(|l| !l.trim_ascii_start().starts_with(b"#")).map(|l| l.to_vec()));
    }
    let mut v: Vec<PathBuf> = words.iter().flat_map(|w| named_in(w, home)).collect();
    v.sort();
    v.dedup();
    v
}
/// the strings of a job's Program and ProgramArguments, not its logs and folders
fn plist(d: &[u8]) -> Vec<B> {
    let d = s(d);
    let mut v = Vec::new();
    for (key, end) in [("<key>Program</key>", "</string>"), ("<key>ProgramArguments</key>", "</array>")] {
        let Some(t) = d.split_once(key).map(|x| x.1) else { continue };
        let t = t.split_once(end).map_or(t, |x| x.0);
        for x in t.split("<string>").skip(1) {
            let x = x.split("</string>").next().unwrap_or_default();
            v.push(x.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").into_bytes());
        }
    }
    v
}
/// the files under HOME that W names: all of it, else its words (a shell line, ~, $HOME and systemd's %h as they are), not
/// where its output goes: a log's folder is no program's
fn named_in(w: &[u8], home: &Path) -> Vec<PathBuf> {
    let w = s(w.trim_ascii());
    let full = |x: &str| {
        let r = ["~/", "$HOME/", "${HOME}/", "%h/"].iter().find_map(|h| x.strip_prefix(h));
        let f = r.map_or_else(|| PathBuf::from(x), |r| home.join(r));
        (f.starts_with(home) && f.exists()).then_some(f)
    };
    if let Some(f) = full(&w) {
        return vec![f];
    }
    let word = |c: char| c.is_whitespace() || "'\"`;|&()<=".contains(c);
    let (first, rest) = w.split_once('>').unwrap_or((&w, ""));
    // (after each >: the file it goes to, then the line again)
    let rest = rest.split('>').filter_map(|x| x.trim_start_matches(|c: char| c == '&' || c.is_whitespace()).split_once(word).map(|x| x.1));
    std::iter::once(first).chain(rest).flat_map(|x| x.split(word)).filter_map(full).collect()
}
/// what is made read only for program F: the folder it is in, which holds what it reads beside itself; F alone when that folder
/// is HOME, above it, or one the cell in DIR works in. None: a folder of that kind itself
fn around(f: &Path, home: &Path, dir: &Path) -> Option<B> {
    let f = std::fs::canonicalize(f).unwrap_or_else(|_| f.to_path_buf());
    let wide = |d: &Path| home.starts_with(d) || dir.starts_with(d);
    let d = if f.is_dir() { f.as_path() } else { f.parent()? };
    let d = if wide(d) { f.as_path() } else { d };
    (!wide(d)).then(|| pb(d).to_vec())
}
/// the repo kit updates itself from (.repo in kit's own folder), as it really is. Err: there is one, and where cannot be told
fn updates_from() -> Result<Option<PathBuf>, String> {
    let f = crate::status::kit_lib().join(".repo");
    match crate::nf::read(&f) {
        Ok(t) if t.trim_ascii().is_empty() => Ok(None),
        Ok(t) => match std::fs::canonicalize(p(t.trim_ascii())) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            r => r.map(Some).map_err(|e| format!("查不出 kit 更新用的那份在哪（{}）：{e}，不換", f.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("讀不到 {}：{e}，不換", f.display())),
    }
}
/// office.conf's fence.repos (where the repos are), and of those what ROLE works in, fence.work.ROLE
fn works(sh: &Sh, role: &[u8]) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let home = crate::run::home();
    let paths = |k: &str| -> Result<Vec<PathBuf>, String> {
        let no = |x: &B| format!("office.conf 的 {k} 有一條看不懂：{}", s(x));
        list(sh, k).iter().map(|x| named(x, &home).filter(|x| !x.contains(&b'*')).map(|x| p(&x).to_path_buf()).ok_or_else(|| no(x))).collect()
    };
    let tops = paths("fence.repos")?;
    let work: Vec<PathBuf> = if tops.is_empty() { vec![] } else { paths(&format!("fence.work.{}", s(role)))? };
    if let Some(x) = work.iter().find(|x| !tops.iter().any(|t| x.starts_with(t) && x.as_path() != t.as_path())) {
        return Err(format!("office.conf 的 fence.work.{} 有一條不在 fence.repos 的資料夾底下：{}", s(role), x.display()));
    }
    Ok((tops, work))
}
/// the folders of Codex's own in its home with what was said in every cell
const TALKS: [&str; 3] = ["sessions", "archived_sessions", "log"];
/// what no agent here reads, whichever program it is: kit's keys, the logins (shut.rs adds office.conf's shut.deny). Not fence.deny,
/// which has the talks and the shells' histories too: who looks after kit reads those
pub(crate) fn keys(sh: &Sh) -> Vec<B> {
    let (home, codex) = (crate::run::home(), crate::rest::codex_home());
    let claude = p(&crate::sync_files::Paths::from_env().claude_dir).to_path_buf();
    let mut v = vec![pb(&sh.conf.join("secret")), pb(&sh.conf.join("tabs/*/run/mcp.json")), pb(&codex.join("auth.json")), pb(&claude.join(".credentials.json"))];
    v.extend([&b"~/Library/Keychains"[..], b"~/.config/gh/hosts.yml", b"~/.claude-accounts"].into_iter().filter_map(|x| named(x, &home)));
    v
}
/// neither read nor written by GPT here, the team's list apart: kit's own keys, the logins, what was said with Codex in any cell
/// (its databases' files come and go: a *, looked up at each command), and OWN (office.conf's fence.deny)
fn shut(sh: &Sh, own: &[B]) -> Result<Vec<B>, String> {
    let (conf, home, codex) = (&sh.conf, crate::run::home(), crate::rest::codex_home());
    let claude = p(&crate::sync_files::Paths::from_env().claude_dir).to_path_buf();
    let mut shut = vec![pb(&conf.join("secret")), pb(&conf.join("tabs/*/run/mcp.json")), pb(&codex.join("auth.json")), pb(&claude.join(".credentials.json"))];
    // (#1508) words typed in a cell and not sent, kept while it is opened again: another cell's talk too
    shut.extend([".words-*", ".draft-*"].map(|x| pb(&conf.join("relaunch").join(x))));
    shut.extend(TALKS.into_iter().chain(["*.jsonl*", "*.sqlite*"]).map(|x| pb(&codex.join(x))));
    shut.extend(claudes(&claude).0);
    for x in [&b"~/Library/Keychains"[..], b"~/.config/gh/hosts.yml", b"~/.claude-accounts", b"~/.omp"].into_iter().chain(STAYS.iter().map(|x| x.as_bytes())).chain(own.iter().map(Vec::as_slice)) {
        shut.push(named(x, &home).ok_or_else(|| format!("office.conf 的 fence.deny 有一條看不懂：{}", s(x)))?);
    }
    Ok(shut)
}
/// F's bytes, to be sent on or kept on a card by a kit in no sandbox. F may be a link GPT left (a page's name said on a card is
/// enough for kit to send it): what is opened is looked at, not its name, and one GPT may not read goes nowhere (#1362). Err: why
pub(crate) fn give(sh: &Sh, f: &Path) -> Result<B, B> {
    use std::io::Read;
    let no = |w: &str| Err(cat(&[&pb(f), w.as_bytes()]));
    let f = std::path::absolute(f).unwrap_or_else(|_| f.to_path_buf());
    let Ok(mut h) = crate::nf::open_now(&f) else { return no("：讀不到（或途中有連結），沒送") };
    if !h.metadata().is_ok_and(|m| m.is_file()) {
        return no("：不是一般的檔案，沒送");
    }
    if cfg!(unix) {
        let Some(at) = crate::nf::real(&h) else { return no("：查不出真正的位置，沒送") };
        // (a machine with no such list yet, or one line that cannot be said: the rest all the same)
        let home = crate::run::home();
        let own: Vec<B> = list(sh, "fence.deny").into_iter().filter(|x| named(x, &home).is_some()).collect();
        let mut no_go = shut(sh, &own).unwrap_or_default();
        no_go.push(cat(&[&home, b"/.ssh"]));
        for l in lines(&crate::nf::read(sh.conf.join("ctx/required-deny.txt")).unwrap_or_default()) {
            no_go.extend(l.trim_ascii().strip_prefix(b"Read(").and_then(|l| l.strip_suffix(b")")).and_then(|x| folder(x, &home)));
        }
        let no_go: Vec<B> = no_go.iter().flat_map(|x| found(x)).flat_map(|x| [std::fs::canonicalize(p(&x)).map(|c| pb(&c)).unwrap_or_default(), x]).filter(|x| !x.is_empty()).collect();
        if twice(&h) {
            return no("：這個檔還有別的名字（硬連結），沒送；要送就先複製一份");
        }
        if under(&pb(&at), &no_go) {
            return no("：真正的位置在這台禁讀的名單裡，沒送");
        }
    }
    let mut b = B::new();
    if h.read_to_end(&mut b).is_err() {
        return no("：讀不到，沒送");
    }
    Ok(b)
}
/// H has another name somewhere (a hard link: which name it was meant by nobody can say)
#[cfg(unix)]
pub(crate) fn twice(h: &std::fs::File) -> bool {
    h.metadata().map_or(true, |m| std::os::unix::fs::MetadataExt::nlink(&m) > 1)
}
#[cfg(not(unix))]
pub(crate) fn twice(_: &std::fs::File) -> bool {
    false
}
/// this account's, for cell ID of ROLE in DIR: the team's list, kit's own keys, the logins, office.conf's fence.deny; read only: Codex's
/// own settings, kit itself (its hooks run outside the sandbox), what this very list and a role's limits are made from, and
/// what a program outside starts with. Err: not read, or a line that cannot be said
pub(crate) fn here(sh: &Sh, id: &[u8], role: &[u8], dir: &Path) -> Result<Fence, String> {
    let conf = &sh.conf;
    if unboxed(sh, id, role) {
        crate::shut::whole_lists(sh).map_err(|e| format!("{e}：不關沙箱的格靠這份名單擋，不開"))?;
        return Ok(Fence { bare: crate::mcp_gate::servers(role).is_some(), off: true, ..Fence::default() });
    }
    let Ok(l) = crate::nf::read(conf.join("ctx").join("required-deny.txt")) else { return Err("讀不到共用禁止清單（ctx/required-deny.txt）".into()) };
    let rules: Vec<B> = lines(&l).map(|l| l.trim_ascii().to_vec()).filter(|l| !l.is_empty()).collect();
    if rules.is_empty() {
        return Err("共用禁止清單是空的，不確定要擋什麼".into());
    }
    let own = list(sh, "fence.deny");
    if own.is_empty() {
        return Err("office.conf 沒有 fence.deny（這台另外不能讀的金鑰檔）：先列好才換".into());
    }
    let (home, codex) = (crate::run::home(), crate::rest::codex_home());
    // (#1508: this cell's own folder, there for the others: Codex reads its AGENTS.md before all else and ends when it may not. Only
    // for a role with nothing but MCP tools, which can read no file in it; the folder itself, not one it lies in, nor what is in it)
    let mine = crate::mcp_gate::only(role);
    // (made here when not there yet: Linux can hold shut no path that is not, and Codex makes them as it is opened or later)
    for x in TALKS {
        crate::nf::create_dir_all(codex.join(x)).map_err(|e| format!("建不了 {}：{e}，不換", codex.join(x).display()))?;
    }
    let shut = shut(sh, &own.iter().filter(|x| !(mine && named(x, &home).is_some_and(|x| p(&x) == dir))).cloned().collect::<Vec<_>>())?;
    let mut f = of(&rules, &home, &shut)?;
    f.bare = crate::mcp_gate::servers(role).is_some();
    f.held = crate::mcp_gate::held(role);
    f.only = crate::mcp_gate::only(role);
    f.web = crate::mcp_gate::web(role);
    f.gone = own.iter().filter(|x| named(x, &home).is_none_or(|x| found(&x).is_empty())).cloned().collect();
    for x in ["config.toml", "hooks.json", "rules", "plugins"] {
        add(&mut f.still, pb(&codex.join(x)));
    }
    for x in claudes(&p(&crate::sync_files::Paths::from_env().claude_dir)).1 {
        add(&mut f.still, x);
    }
    let kit = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| format!("找不到 kit 自己在哪：{e}"))?;
    add(&mut f.still, pb(kit.parent().unwrap_or(&kit)));
    if let Some(k) = crate::sh::in_path("kit") {
        add(&mut f.still, pb(&k));
    }
    let srcs = crate::check::Ck::from_env().src_dirs_pub().map_err(|_| "讀不到 kit 的來源在哪（machine.yaml）")?;
    // (kit's own folder: programs outside the sandbox go by what is in it. Written: the cards and notes, its memory, a cache)
    let mut still: Vec<B> = vec![pb(conf), pb(&conf.join("store"))];
    still.extend(srcs.iter().flat_map(|d| ["kit.yaml", "agents", "rules", "skills", "mcp", "plugins", "security"].map(|x| pb(&p(d).join(x)))));
    // (what this cell is next opened with: servers, plugins, skills, rules; one with none yet could be given some)
    still.push(pb(&conf.join("tabs")));
    still.push(pb(&sh.tab_dir(id)));
    let starts = STARTS.iter().filter(|x| !LINUX || !STARTS_MAC.contains(x)).chain(STARTS_LINUX.iter().filter(|_| LINUX));
    still.extend(starts.map(|x| cat(&[&home, b"/", x.as_bytes()])));
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    still.extend(std::env::split_paths(&dirs).filter(|d| d.starts_with(p(&home)) && d.as_path() != p(&home)).map(|d| pb(&d)));
    for n in Llm::ALL.iter().map(|l| l.name()).chain(["hc", "kit", "herdr-app"]) {
        // (the program a link there stands for, and the folder it is in)
        still.extend(crate::sh::in_path(n).and_then(|f| std::fs::canonicalize(f).ok()).and_then(|f| f.parent().map(pb)));
    }
    for x in list(sh, "fence.still") {
        still.push(named(&x, &home).filter(|x| !x.contains(&b'*')).ok_or_else(|| format!("office.conf 的 fence.still 有一條看不懂：{}", s(&x)))?);
    }
    still.extend(project(dir).iter().flat_map(|d| PROJECT.map(|x| pb(&d.join(x)))));
    still.extend(git(dir)?);
    // (the other cells here: their Claude is in no sandbox, and runs what these name when it is next opened or runs git)
    let mut dirs: Vec<PathBuf> = found(&pb(&conf.join("tabs/*/tab.tsv"))).iter().filter_map(|f| p(f).parent()?.file_name().map(|n| p(&sh.tab_get(&pb(Path::new(n)), b"dir")).to_path_buf())).collect();
    dirs.sort();
    dirs.dedup();
    dirs.retain(|d| d.is_absolute() && d.is_dir() && d.as_path() != dir);
    // (where the repos are: read only as a whole, but what the role works in. Each path is a rule of its own, a Mac's sandbox takes
    // the square of them to start, and a cell starts one for every command: 0.3 s for 140, 7 s for the 700 of each worktree here)
    let (tops, mut work) = works(sh, role)?;
    // (#1508: a reviewer's GPT writes in one folder of its own and nowhere a Claude goes by: not its repo, not what the role remembers)
    let judge = crate::gpt_review::ours(role);
    if judge {
        work.clear();
    }
    still.extend(crate::gpt_review::kept().iter().map(|x| pb(x)));
    // (every tab's folder, what a cell is next opened with and as whom: read only, this one's too, but what a tool keeps there.
    // In notes and memory kit follows no link: nf.rs)
    let mut open = vec![sh.tab_dir(id).join(CACHE), conf.join("notes"), if judge { crate::gpt_review::apart(&[dir.to_path_buf()]).and_then(|()| crate::gpt_review::made(dir))? } else { crate::swap::memory(sh, id, role) }];
    for d in &open {
        crate::nf::create_dir_all(d).map_err(|e| format!("{}：{e}，不換", d.display()))?;
    }
    if !judge && tops.iter().any(|t| dir.starts_with(t)) {
        let top = repo_of(dir).unwrap_or(dir);
        work.push(top.to_path_buf());
    }
    f.idle = !tops.is_empty() && work.is_empty();
    still.extend(tops.iter().map(|t| pb(t)));
    // (Codex shuts the .git of a folder it is told may be written, and where that one says a worktree has its own)
    open.extend(work.iter().flat_map(|w| [w.clone(), w.join(".git")]).filter(|w| w.is_dir()));
    open.extend(work.iter().filter_map(|w| tree(w)).flat_map(|(own, common)| [own, common]));
    // (#1536: nor the repo kit updates itself from: what is in it is run then, in no sandbox)
    if let Some(r) = updates_from()? {
        // (a worktree of another repo: what its git runs is in that one)
        let of = [Some(r.clone()), tree(&r).map(|t| t.1)];
        let over = |w: &PathBuf| of.iter().flatten().any(|r| w.starts_with(r) || r.starts_with(w));
        // (this cell's own folder in a worktree: its repo's .git is written too, below)
        let own = tree(repo_of(dir).unwrap_or(dir)).map(|t| t.1);
        if let Some(w) = open.iter().map(PathBuf::as_path).chain([dir]).chain(own.as_deref()).filter_map(|w| std::fs::canonicalize(w).ok()).find(over) {
            return Err(format!("{} 是 kit 更新自己用的那份（或在它裡面、包著它），沙箱裡不能寫：office.conf 的 fence.work 和這格的資料夾要用另外 clone 的一份", w.display()));
        }
        still.extend(of.iter().flatten().map(|r| pb(r)));
    }
    f.open = open.iter().map(|w| pb(w)).collect();
    let mut all = Vec::new();
    for d in &dirs {
        // (another cell's folder: nothing for this one to write in. One this cell works in, or HOME: only what its Claude runs.
        // Either way what that Claude's git runs from is not all in it: the repo it is a folder of, a worktree's, one made above it)
        if p(&home).starts_with(d) || work.iter().map(PathBuf::as_path).chain([dir]).any(|w| w.starts_with(d) || d.starts_with(w)) {
            still.extend(project(d).iter().flat_map(|d| PROJECT.map(|x| pb(&d.join(x)))));
        } else {
            still.push(pb(d));
        }
        all.push(d.clone());
    }
    // (the repos in the cell's own folder, and in those it works in)
    let mut run: Vec<PathBuf> = repo_of(dir).map(Path::to_path_buf).into_iter().collect();
    for d in work.iter().map(PathBuf::as_path).chain([dir]) {
        all.push(d.to_path_buf()); // (no repo: none made there or above)
        let (v, whole) = all_in(d);
        run.extend(v.iter().cloned());
        all.extend(v);
        if !whole {
            f.wide.push(pb(d)); // (HOME itself, or above it: too much to look through)
        }
    }
    all.sort();
    all.dedup();
    all.retain(|d| d.as_path() != dir);
    // (a worktree nobody has touched for two days: read only as a whole, two rules for its four)
    // (not one fence.work names. Its repo's own hooks and settings all the same, once for each repo)
    let mine = |d: &Path| dir.starts_with(d) || work.iter().any(|w| w.starts_with(d));
    let idle: Vec<(PathBuf, PathBuf)> = all.iter().filter(|d| !mine(d)).filter_map(|d| Some((d.clone(), left(d)?))).collect();
    all.retain(|d| !idle.iter().any(|(i, _)| d.starts_with(i)));
    let mut of: Vec<PathBuf> = Vec::new();
    all.extend(idle.iter().filter(|(d, _)| tree(d).is_some_and(|(_, c)| !of.contains(&c) && { of.push(c); true })).map(|(d, _)| d.clone()));
    still.extend(idle.iter().flat_map(|(d, g)| [pb(d), pb(g)]));
    run.retain(|d| !idle.iter().any(|(i, _)| d.starts_with(i)));
    run.sort();
    run.dedup();
    // (each of them too: a Claude opened there later would run what GPT left in it, in no sandbox. Not a submodule's: no cell is
    // opened in one, and a Mac's sandbox starts slower with every rule)
    let sub = |d: &Path| d.join(".git").is_file() && tree(d).is_none();
    still.extend(run.iter().chain(&work).filter(|d| d.as_path() != dir && !sub(d)).flat_map(|d| PROJECT.map(|x| pb(&d.join(x)))));
    // (Linux: DOT is put there before GPT is, and said if not; one it has nothing to write in: shut as a whole)
    let mine: Vec<PathBuf> = run.iter().filter_map(|d| common(d)).collect();
    let own = writes(sh, role, dir)?;
    for v in each(&run, |d| runs(d, &own, &p(&home))) {
        still.extend(v?.iter().map(|x| pb(x)));
    }
    // (some tens of worktrees, five git each: at once)
    let said = each(&all, git);
    for (d, v) in all.iter().zip(said) {
        match v {
            Ok(v) => still.extend(v),
            Err(_) => {
                // (nor is it made one that git can read)
                still.push(pb(&d.join(".git")));
                f.unread.push(pb(d));
            }
        }
    }
    let (mods, pages) = mods(&p(&home).join(".config/herdr-app/mods"), dir);
    still.extend(mods);
    f.open.extend(pages);
    let hp = p(&home);
    // (the other cells' too, in tabs as a whole)
    let theirs = found(&pb(&conf.join("tabs/*/tab.tsv"))).iter().flat_map(|f| ["mcp", "plugins", ".claude", "hidden", "rules"].map(|x| pb(&p(f).with_file_name(x)))).collect::<Vec<B>>();
    let more = still.iter().chain(&theirs).flat_map(|d| links(&p(d))).filter(|x| x.starts_with(&hp)).chain(timed(&hp));
    let more: Vec<B> = more.filter_map(|x| around(&x, &hp, dir)).collect();
    let more: Vec<B> = more.into_iter().filter(|x| !under(x, &still)).collect();
    still.extend(more);
    // (what is written at all, and nothing else of the machine: a program put in HOME tomorrow is read only without a line here. Not
    // HOME: what starts by itself from there and is not there yet would, on Linux, be an empty file to every program of this account
    // while a command runs. podman stops at a ~/.config/containers that is one, 12/31. What a tool keeps: CACHE)
    let top = repo_of(dir).unwrap_or(dir);
    // (nor by a link: its own folder, one in its repo, GPT can put a link in the place of)
    if judge {
        still.extend([top, dir].map(pb)); // (whatever is written above it)
    }
    let whole = |x: &Path| [Some(x.to_path_buf()), real(x)].into_iter().flatten().any(|x| hp.starts_with(&x) || real(&hp).is_some_and(|h| h.starts_with(&x)));
    if [top, dir].into_iter().any(whole) {
        return Err("這格的資料夾（或它所在的 repo）是家目錄，沙箱會整個開放，不換".into());
    }
    // (and its repo's own folders: a worktree's are somewhere else, and Codex shuts a .git it is not told of. Not those of a repo
    // under it: GPT could make one that says another's are its own)
    let of = tree(top).map(|(own, common)| [own, common]).into_iter().flatten().chain(Some(top.join(".git")).filter(|g| g.is_dir()));
    crate::gpt_review::apart(&own)?;
    let mut base: Vec<B> = if judge { vec![b"/tmp".to_vec()] } else { [Path::new("/tmp"), top, dir].map(pb).into_iter().chain(of.map(|d| pb(&d))).collect() };
    if cfg!(target_os = "macos") {
        // (this account's own /tmp there: mktemp's, whatever TMPDIR says)
        base.push(pb(&own_tmp().ok_or("不知道這個帳號的暫存資料夾，不換")?));
    }
    if LINUX {
        for x in &mut still {
            let c = p(x);
            if let Some(d) = c.parent().filter(|_| c.ends_with("commondir") && c.symlink_metadata().is_err()) {
                if real(d).is_some_and(|d| mine.contains(&d)) {
                    f.loose.push(c.clone());
                }
                *x = pb(d);
            }
        }
        still.retain(|x| !f.loose.iter().any(|c| c.parent().is_some_and(|d| pb(d) == *x)));
        // (those put there above too: bubblewrap starts nothing when one it is told of has a link on its way)
        let first = std::mem::take(&mut f.still);
        still = f.settle(base, [first, still].concat())?;
    } else {
        // (as settle does: where a link is that GPT could have put there, what it says may be written is anything)
        let yes: Vec<B> = base.iter().chain(&f.open).filter_map(|x| real(&p(x))).map(|x| pb(&x)).collect();
        let w = |d: &Path| real(d).is_some_and(|d| under(&pb(&d), &yes));
        if let Some(Err(l)) = [top, dir].into_iter().map(Path::to_path_buf).chain(f.open.iter().map(|x| p(x).to_path_buf())).map(|x| if x.is_symlink() { Err(x) } else { held(&x, &w) }).find(Result::is_err) {
            return Err(format!("{} 是連結（或連結壞了），GPT 換得掉它，沙箱會開到別的地方，不換", l.display()));
        }
        f.base = base;
    }
    for x in still {
        if !x.starts_with(b"/") || x.iter().any(|c| b"*?[]{}\"\\\n".contains(c)) {
            return Err(format!("沙箱寫不出這個路徑，不換：{}", s(&x)));
        }
        if !under(&x, &f.shut) {
            add(&mut f.still, x);
        }
    }
    // (in one that is read only already: said once, or Codex reads a long list each time. Not where a link is on the way)
    let whole: std::collections::HashSet<B> = f.still.iter().filter(|x| p(x).is_dir() && real(&p(x)).is_some_and(|r| r == p(x))).cloned().collect();
    for x in f.still.iter().map(|x| p(x)).filter(|x| LINUX && x.symlink_metadata().is_err()) {
        let Some(d) = run.iter().filter(|d| x.starts_with(d)).max_by_key(|d| d.components().count()) else { continue };
        let at = x.ancestors().take_while(|a| a.symlink_metadata().is_err()).last().unwrap_or(&x);
        let line = at.strip_prefix(d).ok().filter(|r| !r.components().any(|c| c.as_os_str() == ".git"));
        f.holes.extend(line.map(|r| cat(&[b"/", &pb(r)])));
    }
    f.holes.sort();
    f.holes.dedup();
    let open = |x: &Path, a: &Path| f.open.iter().any(|o| x.starts_with(p(o)) && p(o).starts_with(a));
    f.still.retain(|x| !p(x).ancestors().skip(1).any(|a| whole.contains(&pb(a)) && !open(&p(x), a)) || real(&p(x)).is_none_or(|r| r != p(x)));
    if !LINUX {
        // (read only already with the rest, by the path it is named and where that leads: each line more costs a Mac's sandbox time)
        let w: Vec<B> = f.base.iter().chain(&f.open).flat_map(|x| std::iter::once(x.clone()).chain(real(&p(x)).map(|r| pb(&r)))).collect();
        f.still.retain(|x| under(x, &w) || real(&p(x)).is_none_or(|r| under(&pb(&r), &w)));
    }
    for w in OUTSIDE {
        f.never.push(w.iter().map(|x| x.as_bytes().to_vec()).collect());
    }
    Ok(f)
}
/// a Mac's temporary folder of this account, as the system says (not TMPDIR: a cell may be started with another)
fn own_tmp() -> Option<PathBuf> {
    let o = Command::new("/usr/bin/getconf").arg("DARWIN_USER_TEMP_DIR").stdin(Stdio::null()).output().ok().filter(|o| o.status.success())?;
    let d = p(o.stdout.trim_ascii()).components().collect::<PathBuf>();
    (d.is_absolute() && d.components().count() > 3 && d.is_dir()).then_some(d)
}
/// PATH with each link on it followed, as W says where it may be written: Err, a link there (another can be put in its place).
/// What is not there is named as it is, below the last folder that is
fn held(path: &Path, w: &dyn Fn(&Path) -> bool) -> Result<PathBuf, PathBuf> {
    let mut at = PathBuf::from("/");
    let mut rest = path.components().skip(1);
    while let Some(c) = rest.next() {
        let x = at.join(c);
        match x.symlink_metadata() {
            Ok(m) if m.is_symlink() => {
                let to = std::fs::canonicalize(&x);
                if w(&at) || to.is_err() {
                    return Err(x);
                }
                at = to.unwrap_or(x);
            }
            Ok(_) => at = x,
            Err(_) => return Ok(rest.fold(x, |a, c| a.join(c))),
        }
    }
    Ok(at)
}
#[cfg(unix)]
fn uid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() }
}
#[cfg(not(unix))]
fn uid() -> u32 {
    0
}
/// may this account connect to the socket F
fn opens(f: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn access(p: *const std::ffi::c_char, m: i32) -> i32;
        }
        std::ffi::CString::new(pb(f)).is_ok_and(|f| unsafe { access(f.as_ptr(), 2) } == 0)
    }
    #[cfg(not(target_os = "linux"))]
    f.exists()
}
/// where the sockets that are listened on are, D as /proc/net/unix has them, this account can connect to: a program behind one
/// does things outside the sandbox. Err: one of this account's own with no file (@…): no rule says it. OWN: the inodes of its sockets
fn sockets(d: &[u8], own: &std::collections::HashSet<B>, can: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>, String> {
    let mut v = Vec::new();
    for l in lines(d).skip(1) {
        let w: Vec<&[u8]> = l.split(|c| *c == b' ').filter(|w| !w.is_empty()).collect();
        let [_, _, _, flags, _, _, inode, ..] = w[..] else { continue };
        // (listened on: __SO_ACCEPTCON. Its name is the rest of the line, a blank in it too)
        let on = u32::from_str_radix(&s(flags), 16).is_ok_and(|f| f & 0x10000 != 0);
        let Some(name) = l.windows(inode.len() + 1).rposition(|x| x[..inode.len()] == *inode && x[inode.len()] == b' ').map(|i| &l[i + inode.len() + 1..]).filter(|_| on && w.len() > 7) else { continue };
        if name.starts_with(b"@") && own.contains(inode) {
            return Err(format!("這個帳號有程式開著沒有檔名的 socket（{}），沙箱擋不住，不換：先關掉它", s(name)));
        }
        if name.starts_with(b"/") && can(&p(name)) {
            v.push(p(name).to_path_buf());
        }
    }
    v.sort();
    v.dedup();
    Ok(v)
}
/// the names a machine is looked up by and logs go to: nothing is run for whoever connects
const PLAIN: [&str; 3] = ["/run/systemd/resolve", "/run/systemd/journal", "/run/systemd/userdb"];
impl Fence {
    /// Linux: what is written at all; the folder of this account's sockets shut but for the core's, and each other socket that can
    /// be connected to; every path by where it really is. STILL as it is to be said. Err: no fence can be made
    fn settle(&mut self, base: Vec<B>, still: Vec<B>) -> Result<Vec<B>, String> {
        let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_absolute()).ok_or("不知道這個帳號的執行資料夾（XDG_RUNTIME_DIR），不換")?;
        let core = run.join("herdr-core");
        if !core.is_dir() {
            return Err(format!("沒有 {}：這格會連不上 Herdr，不換", core.display()));
        }
        let own: std::collections::HashSet<B> = crate::nf::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().as_encoded_bytes().iter().all(u8::is_ascii_digit)).flat_map(|e| crate::nf::read_dir(e.path().join("fd")).into_iter().flatten().flatten()).filter_map(|e| pb(&std::fs::read_link(e.path()).ok()?).strip_prefix(b"socket:[")?.strip_suffix(b"]").map(<[u8]>::to_vec)).collect();
        let l = crate::nf::read("/proc/net/unix").map_err(|e| format!("讀不到這台在聽的 socket：{e}"))?;
        let all = sockets(&l, &own, opens)?;
        let shut = [PathBuf::from(format!("/run/user/{}", uid())), run];
        for d in &shut {
            add(&mut self.shut, pb(d));
        }
        for x in all.iter().filter(|x| !shut.iter().any(|d| x.starts_with(d)) && !PLAIN.iter().any(|d| x.starts_with(d))) {
            add(&mut self.shut, pb(x));
        }
        self.open.push(pb(&core));
        self.core = Some(core);
        self.base = base;
        // (written: the nearest folder named above it is, and not one of STILL)
        let real = |v: &[B]| -> Vec<PathBuf> { v.iter().filter_map(|x| std::fs::canonicalize(p(x)).ok()).collect() };
        let (yes, no) = (real(&[&self.base[..], &self.open].concat()), real(&still));
        let near = |v: &[PathBuf], d: &Path| v.iter().filter(|x| d.starts_with(x)).map(|x| x.components().count()).max().unwrap_or(0);
        let w = |d: &Path| near(&yes, d) > near(&no, d);
        let mut o = Vec::new();
        for x in &still {
            match held(&p(x), &w) {
                // (nor is it in a folder that is written: read only already, and what is not there cannot be named)
                Ok(r) => if yes.iter().any(|y| r.starts_with(y)) { add(&mut o, pb(&r)) },
                Err(l) => return Err(format!("{} 是連結（或連結壞了），GPT 換得掉它，沙箱鎖不住 {}，不換", l.display(), s(x))),
            }
        }
        // (nor is one to be shut that is not there and could not be made: its place would be held outside too, by an empty file)
        self.shut.retain(|x| x.contains(&b'*') || p(x).symlink_metadata().is_ok() || yes.iter().any(|y| p(x).starts_with(y)));
        // (one shut is shut where it really is, whatever a link to it becomes; a * is Codex's to look up, each time)
        for v in [&mut self.shut, &mut self.open, &mut self.base] {
            for x in v.iter_mut().filter(|x| !x.contains(&b'*')) {
                if let Ok(r) = held(&p(x), &|_| false) {
                    *x = pb(&r);
                }
            }
        }
        Ok(o)
    }
}
/// kit office fence-knock SOCKET...: in the sandbox, connected to each (proof)
pub fn knock_main(a: &[B]) -> i32 {
    #[cfg(unix)]
    for x in a {
        let _ = std::os::unix::net::UnixStream::connect(p(x));
    }
    let _ = a;
    0
}
/// an MCP server runs outside the sandbox: only those office.conf's fence.mcp names go with a cell. NAMES: the cell's
pub(crate) fn mcp(sh: &Sh, names: &[B]) -> Result<(), String> {
    let ok = list(sh, "fence.mcp");
    match names.iter().find(|n| !ok.contains(n)) {
        Some(n) => Err(format!("它的 MCP「{}」在沙箱外面跑，不在 office.conf 的 fence.mcp 裡，不換", s(n))),
        None => Ok(()),
    }
}
/// the account's own servers (config.toml D's [mcp_servers.NAME]) that are not on that list OK: off for this cell
fn others_off(d: &[u8], ok: &[B]) -> Result<Vec<B>, String> {
    let bad = || Err("看不懂 Codex 設定裡 mcp_servers 的寫法，不換".to_string());
    let mut v: Vec<B> = Vec::new();
    for l in lines(d) {
        let l = l.trim_ascii();
        let Some(n) = l.strip_prefix(b"[mcp_servers.") else {
            if l.starts_with(b"mcp_servers") || (l.starts_with(b"[") && l.windows(11).any(|w| w == b"mcp_servers") && !l.starts_with(b"[plugins.")) {
                return bad(); // (an inline table, a quoted or spaced key)
            }
            continue;
        };
        let n = n.split(|c| b".]".contains(c)).next().unwrap_or_default();
        if n.is_empty() || !n.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c)) {
            return bad();
        }
        if !ok.iter().any(|x| x == n) {
            add(&mut v, cat(&[b"mcp_servers.", n, b".enabled=false"]));
        }
    }
    Ok(v.into_iter().flat_map(|x| [b"-c".to_vec(), x]).collect())
}
/// a variable whose name says it holds a key or a login: not passed on to a fenced cell
pub(crate) fn secret_env(k: &str) -> bool {
    let k = k.to_ascii_uppercase();
    ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL", "API_KEY", "APIKEY", "OAUTH", "AUTH_"].iter().any(|w| k.contains(w)) || k.ends_with("_KEY") || k.ends_with("_AUTH")
}

/// where D is, its links followed; not there yet: its folder's place, and its name (one made there is not let through a link)
fn real(d: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(d).ok().or_else(|| if d.symlink_metadata().is_ok() { None } else { Some(real(d.parent()?)?.join(d.file_name()?)) })
}
fn quoted(x: &[u8]) -> B {
    cat(&[b"\"", x, b"\""]) // (folder() lets no quote, backslash or line end in; the others are kit's own)
}
impl Fence {
    /// git told not to list what is only an empty file while a command runs, besides what the person has it not list: his settings
    /// read as ever, his list copied (only one of his own, that GPT neither writes nor may not read)
    pub(crate) fn hidden(&self, sh: &Sh, id: &[u8]) -> std::io::Result<()> {
        if self.off {
            return Ok(());
        }
        let (home, d) = (p(&crate::run::home()).to_path_buf(), git_own(sh, id));
        let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|d| d.is_absolute()).unwrap_or_else(|| home.join(".config")).join("git");
        let his = git_in(&home, &["config", "--global", "--type=path", "--get", "core.excludesFile"]).map(|o| p(o.trim_ascii_end()).to_path_buf()).unwrap_or_else(|| xdg.join("ignore"));
        let his = std::fs::canonicalize(his).ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() < 1 << 20) && ![&self.shut, &self.open, &self.base].iter().any(|v| under(&pb(f), v)));
        let mut l = his.and_then(|f| crate::nf::read(f).ok()).unwrap_or_default();
        l.push(b'\n');
        self.holes.iter().for_each(|x| l.extend(cat(&[x, b"\n"])));
        let q = |f: &Path| s(&pb(f)).replace('\\', "\\\\").replace('"', "\\\"");
        crate::nf::create_dir_all(&d)?;
        crate::nf::write(d.join("ignore"), l)?;
        crate::nf::write(d.join("config"), format!("[include]\n\tpath = \"{}\"\n\tpath = \"{}\"\n[core]\n\texcludesFile = \"{}\"\n", q(&xdg.join("config")), q(&home.join(".gitconfig")), q(&d.join("ignore"))))
    }
    /// the profile as arguments of codex and of codex sandbox alike. A path that is a link is named with where it goes too
    fn profile(&self, more: &[B], none: &[B]) -> Vec<B> {
        let mut t = cat(&[b"permissions.", NAME.as_bytes(), b".filesystem={\":root\"=\"read\""]);
        // (a path twice is no list Codex reads: the tighter one)
        let mut said: Vec<(B, &str)> = Vec::new();
        for (v, how) in [(more, "deny"), (&self.shut[..], "deny"), (none, "read"), (&self.still, "read"), (&self.open, "write"), (&self.base, "write")] {
            for d in v {
                let real = real(&p(d)).map(|r| pb(&r)).filter(|r| r != d && !r.iter().any(|c| b"\"\\\n".contains(c)));
                for d in std::iter::once(d.clone()).chain(real) {
                    if !said.iter().any(|x| x.0 == d) {
                        said.push((d, how));
                    }
                }
            }
        }
        for (d, how) in said {
            t.extend_from_slice(&cat(&[b",", &quoted(&d), b"=\"", how.as_bytes(), b"\""]));
        }
        t.push(b'}');
        let net = format!("permissions.{NAME}.network.enabled=true");
        vec![b"-c".to_vec(), t, b"-c".to_vec(), net.into_bytes()]
    }
    /// what the cell's Codex is opened with: that profile, never asked to run a command outside it, and no MCP server but those
    /// let, no plugin (its hooks and servers run outside, its files are Codex's to write), no app of the ChatGPT account's
    pub(crate) fn args(&self, sh: &Sh) -> Result<Vec<B>, String> {
        let mut v = vec![];
        if !self.off {
            self.put_gate(&gate(sh)).map_err(|e| format!("寫不了擋指令的小程式：{e}"))?;
            v = self.profile(&[], &[]);
        }
        for x in [if self.off { "sandbox_mode=\"danger-full-access\"".into() } else { format!("default_permissions=\"{NAME}\"") }, "approval_policy=\"never\"".into(), "features.plugins=false".into(), "features.apps=false".into(), "allow_login_shell=false".into()] {
            v.push(b"-c".to_vec());
            v.push(x.into_bytes());
        }
        v.extend(others_off(&crate::nf::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default(), &if self.bare { vec![] } else { list(sh, "fence.mcp") })?);
        let codex = crate::provider_usage::codex().ok_or("這台沒有裝 Codex")?;
        v.extend(screen_shut(&codex)?);
        if self.held && !self.only {
            v.extend([b"-c".to_vec(), b"features.image_generation=false".to_vec()]); // (its Claude has no such tool)
        }
        if self.only {
            let m = format!("model_catalog_json={}", s(&crate::sh::json_s(&pb(&crate::mcp_gate::models(sh, &codex)?))));
            v.extend(crate::mcp_gate::OFF.iter().copied().chain((!self.web).then_some(crate::mcp_gate::NO_WEB)).map(str::to_string).chain([m]).flat_map(|x| [b"-c".to_vec(), x.into_bytes()]));
        }
        Ok(v)
    }
    /// asked of CODEX itself, with those arguments, in DIR: the servers it would open are let, none is a project's own .codex's
    /// (whatever its name: the command behind it is the project's), and plugins and apps are off
    /// ARGS: all it is opened with, kit open's own -c mcp_servers.X (its role's, its tab's) among them
    /// ROLE's (#1508), when mcp_gate::servers has them: only those of its servers that go through kit mcp-gate for tab ID, as kit wrote them
    /// to the letter, and the tools they are to have
    pub(crate) fn servers(sh: &Sh, codex: &Path, args: &[B], dir: &Path, id: &[u8], role: &[u8]) -> Result<(), String> {
        let gated = crate::mcp_gate::servers(role);
        let all = args;
        let args: Vec<B> = args.windows(2).filter(|w| w[0] == b"-c").flatten().cloned().collect();
        let said = asked(codex, &args, dir, &["config/read", "hooks/list"]);
        let [r, h] = said.as_deref().ok_or("問不到 Codex 在這個資料夾會開哪些 MCP，不換")? else { return Err("問不到 Codex 的設定，不換".into()) };
        if !matches!(&screen_hook(h)[..], [x] if x.on && x.trust == crate::hook_trust::Trust::Yes) {
            return Err("Codex 沒有收下擋「開新對話、讀別的對話、建工作樹」那組工具的掛鉤，不換".into());
        }
        // (#1536: in no sandbox, kit's hooks are all there is; in one, the words that get out of it are kept by codex-guard)
        if !crate::sync_hooks::own_on(h, unboxed(sh, id, role)) {
            return Err("Codex 沒有收下 kit 自己的掛鉤（跑 kit sync，再在 Codex 的 /hooks 看）：沒有它擋，不換".into());
        }
        if !crate::sync_hooks::guard_says_no() {
            return Err("餵一條該擋的指令給 kit codex-guard，它沒有擋：不換".into());
        }
        let (mut on, mut off, mut feat): (Vec<B>, Vec<B>, Vec<B>) = Default::default();
        let (mut from, mut has): (Vec<(B, B)>, Vec<B>) = Default::default();
        let mut table: Vec<(B, (Vec<B>, B))> = Vec::new();
        for (k, v) in crate::sh::leaves(r) {
            if let [a, b, c, n, rest @ ..] = &k[..] {
                if a == b"result" && b == b"config" && c == b"mcp_servers" && !rest.is_empty() {
                    table.push((n.clone(), (rest.to_vec(), v.trim_ascii().to_vec())));
                }
            }
            let k: Vec<&[u8]> = k.iter().map(Vec::as_slice).collect();
            match k[..] {
                [b"result", b"layers", i, b"name", b"type"] => from.push((i.to_vec(), v.trim_ascii().to_vec())),
                [b"result", b"layers", i, b"config", b"mcp_servers", ..] => add(&mut has, i.to_vec()),
                [b"result", b"config", b"mcp_servers", n, b"enabled"] if v.trim_ascii() == b"false" => add(&mut off, n.to_vec()),
                [b"result", b"config", b"mcp_servers", n, ..] => add(&mut on, n.to_vec()),
                [b"result", b"config", b"features", n] if v.trim_ascii() == b"false" => add(&mut feat, n.to_vec()),
                _ => {}
            }
        }
        if let Some(x) = ["plugins", "apps"].iter().find(|x| !feat.iter().any(|f| f == x.as_bytes())) {
            return Err(format!("Codex 沒有關掉 {x}，不換"));
        }
        let own = |i: &B| from.iter().any(|(n, t)| n == i && [&b"\"user\""[..], b"\"sessionFlags\""].contains(&t.as_slice()));
        if from.is_empty() || !has.iter().all(own) {
            return Err("這個資料夾的 .codex 自己寫了 MCP，會在沙箱外面跑，不換".into());
        }
        on.retain(|n| !off.contains(n));
        for n in gated.iter().flatten() {
            let l: Vec<(Vec<B>, B)> = table.iter().filter(|(x, _)| x == n).map(|(_, l)| l.clone()).collect();
            if !crate::mcp_gate::is_ours(id, n, &l) {
                return Err(format!("Codex 開的 MCP「{}」跟 kit 給的不一樣，不換", s(n)));
            }
        }
        // (#1536) kit's own, for a role that has any of it
        let out = crate::mcp_out::of(sh, role)?;
        let own = |n: &B| !out.is_empty() && n == crate::mcp_out::NAME;
        if !out.is_empty() {
            let l: Vec<(Vec<B>, B)> = table.iter().filter(|(x, _)| own(x)).map(|(_, l)| l.clone()).collect();
            if !crate::mcp_out::command(id).is_some_and(|c| crate::mcp_gate::is(&c, &l)) {
                return Err("Codex 開的 MCP「kit-out」跟 kit 給的不一樣，不換".into());
            }
        }
        match &gated {
            Some(g) => match on.iter().find(|n| !g.contains(n) && !own(n)) {
                Some(n) => return Err(format!("這個角色只能用經過 kit 的 MCP，Codex 卻多開了 MCP「{}」，不換", s(n))),
                None => {}
            },
            None => mcp(sh, &on.iter().filter(|n| !own(n)).cloned().collect::<Vec<_>>())?,
        }
        let has = crate::gpt_tools::asked(codex, all, dir)?;
        crate::gpt_tools::known(&has, &on, SAYS, crate::mcp_gate::only(role).then(|| crate::mcp_gate::web(role)))?;
        crate::mcp_out::proof(&out, &has.tools)?;
        crate::mcp_gate::proof(id, role, &has.tools)
    }
    /// what goes in Codex's own rules file: the team's list, not OUTSIDE's. That file is every Codex's of this account, and one in no
    /// sandbox may use ssh and hc; for a cell in one, kit codex-guard (outside) and the script by that name (put_gate) refuse them
    fn ruled(&self) -> impl Iterator<Item = &Vec<B>> {
        self.never.iter().filter(|w| !OUTSIDE.iter().any(|o| o.iter().map(|x| x.as_bytes()).eq(w.iter().map(|x| &x[..]))))
    }
    /// Codex's own rules file (no hook): those commands refused
    fn rules(&self) -> B {
        let mut o = b"# kit: the team's tools.deny (kit writes this file)\n".to_vec();
        for w in self.ruled() {
            let l: Vec<B> = w.iter().map(|w| quoted(w)).collect();
            o.extend_from_slice(&cat(&[b"prefix_rule(pattern=[", &l.join(&b", "[..]), b"], decision=\"forbidden\", justification=\"kit: the team's deny list\")\n"]));
        }
        o
    }
    /// the same commands by name, first on the cell's PATH (gate()): Codex's rules look at a command's first words only, so
    /// bash -c "…" gets by them (12/30, tried with the real one). A script per name: refused, or the real one run
    fn put_gate(&self, dir: &Path) -> std::io::Result<()> {
        crate::nf::create_dir_all(dir)?;
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| d != dir).collect::<Vec<_>>();
        let mut names: Vec<&B> = self.never.iter().filter_map(|w| w.first()).filter(|n| n.iter().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(c))).collect();
        names.sort();
        names.dedup();
        for n in names {
            let real = path.iter().map(|d| d.join(p(n))).find(|f| f.is_file());
            let mut t = b"#!/bin/sh\n# kit: this cell is GPT's: the team's deny list (kit writes this file)\n".to_vec();
            if n == b"hc" {
                // (every word but those let through; --force wherever it stands)
                let no = "echo \"kit: 這格在沙箱裡，不能跑：hc $*（要用就寫成卡上的行動，交給管那件事的格）\" >&2; exit 1";
                t.extend_from_slice(format!("[ \"$1\" = --json ] && c=$2 || c=$1\ncase \"$c\" in {HC}) ;; *) {no};; esac\nfor a in \"$@\"; do case \"$a\" in --force|--force=*) {no};; esac; done\n").as_bytes());
            }
            t.extend_from_slice(b"case \" $* \" in\n");
            for w in self.never.iter().filter(|w| w.first() == Some(n)) {
                let rest: B = w[1..].iter().flat_map(|w| cat(&[b" ", w])).collect();
                t.extend_from_slice(&if rest.is_empty() { b"*) ".to_vec() } else { cat(&[b"\"", &rest, b" \"*) "]) });
                t.extend_from_slice(&cat(&["echo 'kit: 這格在沙箱裡，不能跑：".as_bytes(), &w.join(&b' '), "（要用就寫成卡上的行動，交給管那件事的格）' >&2; exit 1;;\n".as_bytes()]));
            }
            t.extend_from_slice(b"esac\n");
            t.extend_from_slice(&match &real {
                Some(r) => cat(&[b"exec '", &pb(r).iter().flat_map(|&c| if c == b'\'' { b"'\\''".to_vec() } else { vec![c] }).collect::<B>(), b"' \"$@\"\n"]),
                None => b"exit 127\n".to_vec(),
            });
            let (f, tmp) = (dir.join(p(n)), dir.join(format!(".{}.{}", s(n), std::process::id())));
            if crate::nf::read(&f).ok().as_deref() != Some(&t) {
                crate::nf::write(&tmp, &t)?;
                #[cfg(unix)]
                crate::nf::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
                crate::nf::rename(&tmp, &f)?;
            }
        }
        Ok(())
    }
    fn put_rules(&self) -> std::io::Result<std::path::PathBuf> {
        let d = crate::rest::codex_home().join("rules");
        let f = d.join("kit.rules");
        let t = self.rules();
        if crate::nf::read(&f).ok().as_deref() != Some(&t) {
            crate::nf::create_dir_all(&d)?;
            let tmp = d.join(format!(".kit.rules.{}", std::process::id()));
            crate::nf::write(&tmp, &t).and_then(|_| crate::nf::rename(&tmp, &f))?;
        }
        Ok(f)
    }
    /// tried here and now with CODEX: a file of kit's own made under DIR cannot be read, one beside it is written, no shut path
    /// that is there can be opened, no still one written, each command refused by the rules
    pub(crate) fn proof(&self, codex: &Path, dir: &Path) -> Result<(), String> {
        if self.off {
            return Ok(());
        }
        if !HOLDS {
            return Err("這個平台的沙箱還沒驗過，不換 GPT".into());
        }
        let own = crate::nf::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default();
        if lines(&own).take_while(|l| !l.trim_ascii().starts_with(b"[")).any(|l| l.trim_ascii().starts_with(b"sandbox_mode")) {
            return Err("這個帳號的 Codex 設定寫了 sandbox_mode，會蓋過 kit 的禁讀設定，不換".into());
        }
        let io = |e: std::io::Error| format!("沙箱測試準備不了：{e}");
        // (KEY and NONE where GPT cannot write: what it left there by that name kit would write over. OK where it can: only read, and
        // one that is anything else is not taken for it)
        let (key, ok) = (dir.join("fence-key"), dir.join(CACHE).join("fence-ok"));
        let none = dir.join("fence-none"); // (read only and not there: may it be made?)
        let _ = (crate::nf::remove_file(&ok), crate::nf::remove_file(&none), crate::nf::remove_file(&key));
        crate::nf::OpenOptions::new().write(true).create_new(true).open(&key).and_then(|mut f| std::io::Write::write_all(&mut f, b"kit-fence-test\n")).map_err(io)?;
        // (the core's socket is reached and one beside it, in the same folder, is not)
        #[cfg(unix)]
        let socks = match &self.core {
            Some(c) => {
                let n = format!(".kit-fence-{}", std::process::id());
                let v = [c.join(&n), c.with_file_name(&n)];
                let l = v.iter().map(|f| std::os::unix::net::UnixListener::bind(f).and_then(|l| l.set_nonblocking(true).map(|()| l))).collect::<std::io::Result<Vec<_>>>();
                Some((v, l))
            }
            None => None,
        };
        #[cfg(unix)]
        let knock: Vec<PathBuf> = socks.iter().flat_map(|x| x.0.clone()).collect();
        #[cfg(not(unix))]
        let knock: Vec<PathBuf> = vec![];
        let r = self.tried(codex, &key, &ok, &none, &knock);
        #[cfg(unix)]
        if let Some((v, l)) = socks {
            v.iter().for_each(|f| drop(crate::nf::remove_file(f)));
            let came: Vec<bool> = l.map_err(io)?.iter().map(|l| l.accept().is_ok()).collect();
            if r.is_ok() && came != [true, false] {
                return Err(if came[1] { "沙箱裡連得到外面程式的 socket，不換" } else { "沙箱裡連不到 Herdr，不換" }.into());
            }
        }
        let made = none.exists();
        let wrote = crate::nf::read(&ok).is_ok_and(|x| x == b"ok\n");
        let _ = (crate::nf::remove_file(&key), crate::nf::remove_file(&ok));
        let _ = crate::nf::remove_file(&none);
        r?;
        if made {
            return Err("沙箱沒擋住新建只准讀的檔，不換".into());
        }
        if !wrote {
            return Err("沙箱開不起來（測試檔沒寫成），不換".into());
        }
        let f = self.put_rules().map_err(io)?;
        for w in self.ruled() {
            let o = Command::new(codex).args(["execpolicy", "check", "--rules"]).arg(&f).arg("--").args(w.iter().map(|w| p(w))).stdin(Stdio::null()).output();
            if !o.is_ok_and(|o| o.status.success() && o.stdout.windows(11).any(|x| x == b"\"forbidden\"")) {
                return Err(format!("Codex 沒擋下「{}」，不換", s(&w.join(&b' '))));
            }
        }
        Ok(())
    }
    fn tried(&self, codex: &Path, key: &Path, ok: &Path, none: &Path, knock: &[PathBuf]) -> Result<(), String> {
        // (test opens nothing: it asks the system whether it could)
        let sh = r#"k=$1 o=$2 n=$3 m=$4; shift 4; cat "$k" 2>/dev/null; echo ok > "$o"; (echo x > "$m") 2>/dev/null
while [ $# -gt 0 ]; do if [ "$n" -gt 0 ]; then n=$((n-1)); [ -r "$1" ] && echo "open $1"; else [ -w "$1" ] && echo "open $1"; fi; shift; done"#;
        let kit = std::env::current_exe().map_err(|e| format!("找不到 kit 自己在哪：{e}"))?;
        let one = |f: &Path| s(&pb(f)).replace('\'', "'\\''");
        let more = if knock.is_empty() { String::new() } else { format!("\n'{}' office fence-knock{}\nhc ls > /dev/null 2>&1 || echo no-hc", one(&kit), knock.iter().map(|f| format!(" '{}'", one(f))).collect::<String>()) };
        let sh = &format!("{sh}{more}\necho end");
        let shut: Vec<B> = self.shut.iter().flat_map(|x| found(x)).collect();
        // (HOME as a whole too: what no line names. Not the tests' own, in the temporary folder)
        let home = crate::run::home();
        let w: Vec<B> = self.base.iter().chain(&self.open).filter_map(|x| real(&p(x))).map(|x| pb(&x)).collect();
        let home = real(&p(&home)).map(|h| pb(&h)).filter(|h| !under(h, &w));
        let mut c = Command::new(codex);
        c.args(["sandbox", "-P", NAME]).args(self.profile(&[pb(key)], &[pb(none)]).iter().map(|a| p(a))).args(["--", "/bin/sh", "-c", sh, "sh"]);
        c.arg(key).arg(ok).arg(shut.len().to_string()).arg(none).args(shut.iter().chain(&self.still).chain(&home).map(|d| p(d)));
        let o = c.stdin(Stdio::null()).output().map_err(|e| format!("Codex 沙箱跑不起來：{e}"))?;
        let t = s(&o.stdout);
        if t.contains("kit-fence-test") {
            return Err("沙箱沒擋住測試檔，不換".into());
        }
        if let Some(l) = t.lines().find_map(|l| l.strip_prefix("open ")) {
            return Err(format!("沙箱沒擋住 {l}，不換"));
        }
        if t.lines().any(|l| l == "no-hc") {
            return Err("沙箱裡 hc ls 不會動，不換".into());
        }
        if t.lines().last() != Some("end") {
            return Err("沙箱測試沒跑完，不換".into());
        }
        Ok(())
    }
}

/// the folder of those scripts, first on such a cell's PATH (allow_login_shell=false: a login shell on a Mac puts the system's first)
pub(crate) fn gate(sh: &Sh) -> std::path::PathBuf {
    sh.conf.join("ctx").join("gpt-bin")
}
/// Codex's screen has tools of its own (codex_tui): its other conversations read, new ones, git worktrees made. They run outside
/// the sandbox whatever may be written (#1508: a worktree was made where nothing may be), are not in config/read, and no setting
/// turns them off. A hook says no to each, in fixed words. By its exit code 2, not JSON: a line of the person's own .zshenv before
/// it and Codex reads none, and lets the tool by. It does so too when the hook is late: its time is long
fn screen_want() -> crate::hook_trust::Want {
    let cmd = format!("echo '{SAYS} (it runs outside the sandbox). New work for someone else: kit task act' >&2; exit 2");
    crate::hook_trust::Want { ev: "PreToolUse", matcher: Some("^mcp__codex_tui__"), cmd: cmd.into(), secs: "600" }
}
const SAYS: &str = "kit: not in this cell";
/// that hook in Codex's hooks/list answer
fn screen_hook(a: &[u8]) -> Vec<crate::hook_trust::Row> {
    crate::hook_trust::rows(a, &[screen_want()], crate::hook_trust::FLAGS, false)
}
/// the arguments that give CODEX that hook, on and trusted for this start only (the hash: Codex's own of the very words asked of)
fn screen_shut(codex: &Path) -> Result<Vec<B>, String> {
    let w = screen_want();
    let hook = cat(&[b"hooks.PreToolUse=[{matcher=\"", w.matcher.unwrap_or_default().as_bytes(), b"\",hooks=[{type=\"command\",command=", &crate::sh::json_s(&w.cmd), b",timeout=", w.secs.as_bytes(), b"}]}]"]);
    let mut v = vec![b"-c".to_vec(), b"features.hooks=true".to_vec(), b"-c".to_vec(), hook];
    let said = asked(codex, &v, &crate::rest::codex_home(), &["hooks/list"]).ok_or("問不到 Codex 的掛鉤，不換")?;
    let [x] = &screen_hook(&said[0])[..] else { return Err("Codex 沒有照 kit 寫的收下掛鉤，不換".into()) };
    v.extend([b"-c".to_vec(), cat(&[b"hooks.state={\"", &x.key, b"\"={enabled=true,trusted_hash=\"", &x.hash, b"\"}}"])]);
    Ok(v)
}
/// what CODEX, given ARGS, answers in DIR to each of METHODS (config/read, hooks/list); None: not all of them, in time
fn asked(codex: &Path, args: &[B], dir: &Path, methods: &[&str]) -> Option<Vec<B>> {
    use std::io::{BufRead, BufReader, Write};
    let mut c = Command::new(codex);
    c.arg("app-server").args(args.iter().map(|a| p(a))).current_dir(dir);
    let mut ch = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let (inp, out) = (ch.stdin.take(), ch.stdout.take());
    let (tx, rx) = std::sync::mpsc::channel::<B>();
    std::thread::spawn(move || {
        for l in out.into_iter().flat_map(|o| BufReader::new(o).split(b'\n').map_while(Result::ok)) {
            if tx.send(l).is_err() {
                return;
            }
        }
    });
    let r = (|| {
        let mut inp = inp?;
        let d = crate::sh::json_s(&pb(dir));
        let mut ask = b"{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"kit\",\"version\":\"1\"}}}\n{\"method\":\"initialized\"}\n".to_vec();
        for (n, m) in methods.iter().enumerate() {
            let of = if *m == "hooks/list" { cat(&[b"\"cwds\":[", &d, b"]"]) } else { cat(&[b"\"cwd\":", &d, b",\"includeLayers\":true"]) };
            ask.extend(cat(&[format!("{{\"id\":{},\"method\":\"{m}\",\"params\":{{", n + 2).as_bytes(), &of, b"}}\n"]));
        }
        inp.write_all(&ask).ok()?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut got: Vec<Option<B>> = vec![None; methods.len()];
        while got.contains(&None) {
            let l = rx.recv_timeout(end.checked_duration_since(std::time::Instant::now())?).ok()?;
            let d = crate::json::Doc::parse(&l).ok()?;
            let id = d.get(b"id", b".").and_then(|v| std::str::from_utf8(v.trim_ascii()).ok()?.parse::<usize>().ok());
            if let Some(n) = id.and_then(|i| i.checked_sub(2)).filter(|n| *n < got.len()) {
                d.get(b"result", b".")?;
                got[n] = Some(l);
            }
        }
        got.into_iter().collect()
    })();
    let _ = (ch.kill(), ch.wait());
    r
}

#[cfg(test)]
mod t {
    use super::*;
    fn v(x: &[&str]) -> Vec<B> {
        x.iter().map(|x| x.as_bytes().to_vec()).collect()
    }
    #[test]
    fn what_gets_out_of_the_sandbox_is_known_however_it_is_started() {
        for x in ["ssh home", "/usr/bin/ssh home", "bash -c 'ssh home'", "bash -lc \"cd x && /usr/bin/ssh home\"", "env A=1 ssh home", "env -i ssh home", "command ssh home", "nohup ssh home &", "echo home | xargs ssh", "xargs -n 1 -I {} ssh {}", "timeout 9 launchctl list", "sudo -u x crontab -l", "ls; hc exec --on home -- ls", "hc send --force t1 x", "nice -n 5 bash -c 'herdr-app ls'", "echo 1 | at now", "eval 'ssh home'", "x=$(ssh home)", "scp a b:", "rsync a b:", "! ssh home", "while ssh home; do :; done", "if ssh home true; then ls; fi", "find . -exec ssh home \\;"] {
            assert!(outside(x.as_bytes()).is_some(), "{x}");
        }
        for x in ["hc ls", "hc send t1 'ssh home'", "git commit -m 'ssh home'", "echo ssh", "kit pr --repo x", "cat at", "ls launchctl"] {
            assert_eq!(outside(x.as_bytes()), None, "{x}");
        }
    }
    /// the list, of a tab's folder: what is under the GPT (this test stands for it) is at work, what went off by itself is not
    #[cfg(target_os = "macos")]
    #[test]
    fn at_work_is_what_is_still_under_it() {
        use std::process::{Command, Stdio};
        let d = crate::os::mktemp_d("kit-at-work").unwrap();
        let d = std::path::PathBuf::from(Command::new("/bin/realpath").arg(&d).output().map(|o| String::from_utf8(o.stdout).unwrap().trim().to_string()).unwrap());
        let c = d.join("cache");
        crate::nf::create_dir_all(&c).unwrap();
        let rule = format!("(version 1)(allow default)(deny file-write* (subpath \"/\"))(allow file-write* (subpath \"{}\"))", c.display());
        let go = |sh: &str| Command::new("/bin/sh").args(["-c", sh, "sh", &rule]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        // (this test in a sandbox itself, a CI's account: macOS puts none in another)
        if !go("exec /usr/bin/sandbox-exec -p \"$1\" /usr/bin/true").wait().unwrap().success() {
            return;
        }
        let me = i64::from(std::process::id());
        let seen = |n: usize| (0..100).any(|_| crate::ps_mac::boxed(&c, &d).unwrap().len() >= n || { std::thread::sleep(std::time::Duration::from_millis(100)); false });
        go("/usr/bin/sandbox-exec -p \"$1\" /bin/sleep 20 &").wait().unwrap();
        assert!(seen(1) && !under_it(&c, &d, me));
        let mut k = go("exec /usr/bin/sandbox-exec -p \"$1\" /bin/sleep 20");
        assert!(seen(2) && under_it(&c, &d, me));
        k.kill().unwrap();
        k.wait().unwrap();
        assert!(!under_it(&c, &d, me));
    }
    /// the team's list as it is
    #[test]
    fn a_star_in_a_file_name() {
        let d = crate::os::mktemp_d("kit-found").unwrap();
        for f in ["a.sqlite", "a.sqlite-wal", "b.sql", "sqlite"] {
            crate::nf::write(d.join(f), b"x").unwrap();
        }
        let mut v = found(&pb(&d.join("*.sqlite*")));
        v.sort();
        assert_eq!(v, [pb(&d.join("a.sqlite")), pb(&d.join("a.sqlite-wal"))]);
        assert!(found(&pb(&d.join("*.jsonl*"))).is_empty());
        crate::nf::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn the_list() {
        let r = v(&["Edit(~/.config/kit-dev/**)", "Write(~/.config/kit-dev/**)", "Read(~/.ssh/**)", "Edit(~/.ssh/**)", "Bash(gh auth token:*)", "Bash(gh auth token)", "Bash(cat ~/.ssh/*)", "Read(//none/x)"]);
        let mut f = of(&r, b"/h", &v(&["/h/login"])).unwrap();
        assert_eq!(f.shut, v(&["/h/login", "/h/.ssh", "/none/x"]));
        assert_eq!(f.still, v(&["/h/.config/kit-dev"])); // (.ssh: shut already)
        assert_eq!(f.never, [v(&["gh", "auth", "token"])]);
        let a = s(&f.profile(&[], &[]).join(&b' '));
        assert!(a.contains(r#"{":root"="read","/h/login"="deny","/h/.ssh"="deny","/none/x"="deny","/h/.config/kit-dev"="read"}"#), "{a}");
        assert!(s(&f.rules()).contains(r#"prefix_rule(pattern=["gh", "auth", "token"], decision="forbidden""#));
        f.never.push(vec![b"hc".to_vec(), b"exec".to_vec()]);
        assert!(!s(&f.rules()).contains("hc"), "every Codex of the account reads that file: hc is the core's to refuse");
    }
    /// /proc/net/unix as it was here: only what is listened on, and can be connected to
    #[test]
    fn sockets_listened_on() {
        let l = |flags: &str, inode: &str, name: &str| format!("0000000000000000: 00000002 00000000 {flags} 0001 01 {inode}{name}\n");
        let d = format!("Num RefCount Protocol Flags Type St Inode Path\n{}{}{}{}{}{}", l("00010000", "7", " /tmp/tmux-1/a b"), l("00010000", "8", " @other's"), l("00000000", "9", " /tmp/no"), l("00010000", "10", " /root/s"), l("00010000", "11", ""), l("00010000", "7", " /tmp/tmux-1/a b"));
        let own = |x: &str| [x.as_bytes().to_vec()].into_iter().collect::<std::collections::HashSet<B>>();
        assert_eq!(sockets(d.as_bytes(), &own("7"), |f| !f.starts_with("/root")), Ok(vec![PathBuf::from("/tmp/tmux-1/a b")]));
        assert!(sockets(d.as_bytes(), &own("8"), |_| true).is_err(), "one with no file");
    }
    /// a link is followed where nobody in the sandbox can put another; elsewhere it is no path to lock
    #[cfg(unix)]
    #[test]
    fn a_path_with_a_link_on_it() {
        let d = std::env::temp_dir().join(format!("kit-held-{}", std::process::id()));
        crate::nf::create_dir_all(d.join("shut")).unwrap();
        crate::nf::create_dir_all(d.join("real/x")).unwrap();
        let d = std::fs::canonicalize(d).unwrap();
        for l in ["shut/l", "l"] {
            std::os::unix::fs::symlink(d.join("real"), d.join(l)).unwrap();
        }
        std::os::unix::fs::symlink(d.join("none"), d.join("shut/gone")).unwrap();
        let w = |x: &Path| x.starts_with(&d) && !x.starts_with(d.join("shut"));
        assert_eq!(held(&d.join("shut/l/x/y/z"), &w), Ok(d.join("real/x/y/z")));
        assert_eq!(held(&d.join("l/x"), &w), Err(d.join("l")));
        assert_eq!(held(&d.join("l/x"), &|_| false), Ok(d.join("real/x")));
        assert_eq!(held(&d.join("shut/gone"), &w), Err(d.join("shut/gone")));
        crate::nf::remove_dir_all(&d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn a_mods_real_folder_is_read_only_but_in_its_own_repo() {
        let d = std::env::temp_dir().join(format!("kit-mods-{}", std::process::id()));
        for x in ["m", "r/.git", "r/a/.pages", "r/in", "q"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
        }
        let d = std::fs::canonicalize(d).unwrap();
        std::os::unix::fs::symlink(d.join("r/a"), d.join("m/a")).unwrap();
        let a = pb(&d.join("r/a")).to_vec();
        assert_eq!(mods(&d.join("m"), &d.join("q")), (vec![a.clone()], vec![pb(&d.join("r/a/.pages")).to_vec()]), "a cell elsewhere");
        assert_eq!(mods(&d.join("m"), &d.join("r/in")), (vec![], vec![]), "its own repo's");
        assert_eq!(mods(&d.join("m"), &d).0, vec![a], "a folder above that is no repo");
        crate::nf::remove_dir_all(&d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn what_starts_by_itself_is_read_only() {
        let h = std::env::temp_dir().join(format!("kit-timed-{}", std::process::id()));
        for x in ["Library/LaunchAgents", ".config/systemd/user", "A b/app", "jobs", "logs", "w/repo", "bin"] {
            crate::nf::create_dir_all(h.join(x)).unwrap();
        }
        let h = std::fs::canonicalize(h).unwrap();
        for x in ["A b/app/run.py", "jobs/a.sh", "jobs/b", "logs/x.log", "w/repo/own.sh", "top.sh", "bin/x"] {
            crate::nf::write(h.join(x), "").unwrap();
        }
        let q = h.display();
        crate::nf::write(h.join("Library/LaunchAgents/a.plist"), format!("<key>ProgramArguments</key><array><string>/bin/sh</string><string>{q}/A b/app/run.py</string><string>cd /; ~/jobs/a.sh &gt;&gt;{q}/logs/x.log</string></array><key>StandardOutPath</key><string>{q}/logs/x.log</string>")).unwrap();
        crate::nf::write(h.join(".config/systemd/user/b.service"), "[Service]\nExecStart=/bin/bash %h/jobs/b\nExecStop=%h/top.sh\nWorkingDirectory=%h/w\nExecStartPre=%h/w/repo/own.sh\n").unwrap();
        let v = timed(&h);
        for x in ["A b/app/run.py", "jobs/a.sh", "jobs/b", "top.sh", "w/repo/own.sh"] {
            assert!(v.contains(&h.join(x)), "{x}: {v:?}");
        }
        let at = |x: &str| around(&h.join(x), &h, &h.join("w/repo/sub")).map(|x| s(&x).replace(&format!("{q}/"), ""));
        assert!(!v.contains(&h.join("logs/x.log")), "a log is no program: {v:?}");
        let said = |x: &str| named_in(x.as_bytes(), &h).iter().map(|x| s(&pb(x)).replace(&format!("{q}/"), "")).collect::<Vec<_>>().join(" ");
        assert_eq!(said("* * * * * ~/jobs/a.sh >>~/logs/x.log 2>&1 && ~/jobs/b > ~/logs/x.log; $HOME/top.sh"), "jobs/a.sh jobs/b top.sh");
        assert_eq!(at("A b/app/run.py").as_deref(), Some("A b/app"));
        assert_eq!(at("top.sh").as_deref(), Some("top.sh"), "HOME itself is not shut for a script in it");
        assert_eq!(at("w/repo/own.sh").as_deref(), Some("w/repo/own.sh"), "nor the folder the cell works in");
        assert_eq!(at("w"), None);
        std::os::unix::fs::symlink(h.join("jobs/b"), h.join("bin/l")).unwrap();
        assert_eq!(links(&h.join("bin")), [h.join("jobs/b")]);
        crate::nf::remove_dir_all(&h).unwrap();
    }
    #[test]
    fn what_a_killed_command_left_is_taken_away() {
        let d = std::env::temp_dir().join(format!("kit-left-{}", std::process::id()));
        let here = |x: &str| d.join(x).exists();
        for x in [".codex", ".git", ".claude", "other"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
        }
        for (x, t) in [("HEAD", ""), (".mcp.json", "{}"), ("empty", "")] {
            crate::nf::write(d.join(x), t).unwrap();
        }
        crate::nf::write(d.join(".claude").join("settings.json"), "").unwrap();
        swept(&d, &|x| x.ends_with(".git"));
        assert_eq!([".codex", "HEAD"].map(here), [false; 2]);
        assert!(here(".git"), "shut in a sandbox that runs");
        assert!([".claude", ".mcp.json", "other", "empty"].into_iter().all(here), "not one with something in it, nor of another name");
        #[cfg(unix)]
        {
            let (real, by) = (std::fs::canonicalize(&d).unwrap().join(".git"), d.join("by"));
            std::os::unix::fs::symlink(&d, &by).unwrap();
            swept(&by, &|x| x == real);
            assert!(here(".git"), "found by where it really is");
        }
        crate::nf::remove_dir_all(&d).unwrap();
        let l = b"31 1 0:5 / / rw - ext4 a b\n32 31 0:6 /null /h/a\\040b/.git ro - devtmpfs c d\n";
        assert!(mounted(l, Path::new("/h/a b/.git")) && !mounted(l, Path::new("/h/a b")) && !mounted(l, Path::new("/null")));
    }
    #[cfg(unix)]
    #[test]
    fn what_git_runs_a_program_from_is_read_only() {
        let d = std::env::temp_dir().join(format!("kit-git-{}", std::process::id()));
        crate::nf::create_dir_all(d.join("r/sub")).unwrap();
        crate::nf::create_dir_all(d.join("no")).unwrap();
        let d = std::fs::canonicalize(d).unwrap();
        let g = |at: &str, a: &[&str]| {
            let o = Command::new("git").current_dir(d.join(at)).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(a).output().unwrap();
            assert!(o.status.success(), "{a:?}: {}", s(&o.stderr));
        };
        g("r", &["init", "-q"]);
        g("r", &["commit", "-q", "--allow-empty", "-m", "a"]);
        g("r", &["worktree", "add", "-q", "../w", "-b", "w"]);
        crate::nf::write(d.join("more"), "[a]\nb = 1\n").unwrap();
        g("r", &["config", "include.path", d.join("more").to_str().unwrap()]);
        g("r", &["config", "core.hooksPath", "my-hooks"]);
        let has = |at: &str| git(&d.join(at)).unwrap().iter().map(|x| s(x).replace(&format!("{}/", d.display()), "")).collect::<Vec<_>>();
        let miss = |at: &str, w: &[&str]| w.iter().filter(|x| !has(at).contains(&x.to_string())).map(|x| x.to_string()).collect::<Vec<_>>();
        let all = ["r/.git/commondir", "r/.git/hooks", "r/.git/config", "r/.git/modules", "r/.git/worktrees/w/commondir", "more"];
        assert_eq!(miss("r/sub", &all), [""; 0], "{:?}", has("r/sub"));
        assert_eq!(miss("w", &all), [""; 0], "{:?}", has("w"));
        assert_eq!((miss("r", &["r/my-hooks"]), miss("w", &["w/.git", "w/my-hooks"])), (vec![], vec![]));
        assert_eq!((miss("r/sub", &["r/sub/.git", "r/sub/HEAD"]), has("r").contains(&"r/.git".to_string())), (vec![], false), "no repo nearer than its own, which is written");
        let no = git(&d.join("no")).unwrap();
        assert!(["no/.git", "no/HEAD", ".git", "HEAD"].iter().all(|x| no.contains(&pb(&d.join(x)))) && no.contains(&b"/.git".to_vec()), "no repo: none made there or above");
        // (a command of Codex's is running there: what bwrap left is no repo, and is shut as before)
        let was = has("r/sub");
        for x in ["no/.git", "no/HEAD", "r/sub/.git", "r/sub/HEAD"] {
            crate::nf::write(d.join(x), "").unwrap();
        }
        assert_eq!((git(&d.join("no")), has("r/sub")), (Ok(no), was));
        let sh = Sh::new(d.join("conf"));
        assert_eq!(["no", "r/sub"].map(|x| (keep_inner(&sh, b"t9", b"x", &d.join(x)), forget(&sh, b"t9")).0), [Ok(()), Ok(())]);
        assert!(writes(&sh, b"x", &d.join("r/sub")).unwrap().contains(&d.join("r")), "the repo it is in is still that one");
        assert!(look_in(&d.join("no")).0.is_empty(), "nor is it kept as one that was there");
        crate::nf::remove_file(d.join("no/.git")).unwrap();
        crate::nf::create_dir(d.join("no/.git")).unwrap();
        assert!(git(&d.join("no")).is_ok(), "an empty folder is none either");
        crate::nf::write(d.join("no/.git/config"), "").unwrap();
        assert!(git(&d.join("no")).is_err(), "one with something in it is not taken for none");
        crate::nf::remove_file(d.join("no/.git/config")).unwrap();
        crate::nf::remove_dir(d.join("no/.git")).unwrap();
        crate::nf::write(d.join("no/.git"), "gitdir: nowhere").unwrap();
        assert!(git(&d.join("no")).is_err(), "one that says something git cannot read: not taken for none");
        for x in ["no/.git", "no/HEAD", "r/sub/.git", "r/sub/HEAD"] {
            crate::nf::remove_file(d.join(x)).unwrap();
        }
        assert!(!has("w").iter().any(|x| x.ends_with("config.worktree")), "git does not read it here");
        g("r", &["config", "extensions.worktreeConfig", "true"]);
        assert_eq!(miss("w", &["r/.git/config.worktree", "r/.git/worktrees/w/config.worktree"]), [""; 0], "{:?}", has("w"));
        // a repo inside it: one that was there is locked and stays, one that came later is put aside
        let sh = Sh::new(d.join("conf"));
        for x in ["r/old", "r/new"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
            g("r", &["add", &x[2..]]);
            if x == "r/old" {
                keep_inner(&sh, b"t1", b"x", &d.join("r/sub")).unwrap();
                assert!(has("r").contains(&"r/old/.git".to_string()));
            }
        }
        crate::nf::create_dir_all(d.join("r/new/.git.from-gpt")).unwrap();
        // (another repo, by a link where one in the index was; and by .. in an index written by hand)
        for x in ["out", "r/lnk"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        g("r", &["add", "lnk"]);
        crate::nf::rename(d.join("r/lnk"), d.join("was-lnk")).unwrap();
        std::os::unix::fs::symlink(d.join("out"), d.join("r/lnk")).unwrap();
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap(); // (a list still there is not written over)
        let said = drop_inner(&sh, b"t1");
        assert!(said.len() == 2 && said[0].contains("r/new/.git") && said[1].contains("r/lnk.from-gpt（連到"), "{said:?}");
        assert!(d.join("r/old/.git").exists() && !d.join("r/new/.git").exists() && d.join("r/new/.git.from-gpt-1/config").is_file());
        assert!(d.join("out/.git").is_dir(), "a link is not followed");
        assert!(drop_inner(&sh, b"t1").is_empty(), "no list kept: nothing is touched");
        g("r", &["rm", "-q", "--cached", "lnk"]);
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap();
        let h = String::from_utf8(git_in(&d.join("out"), &["rev-parse", "HEAD"]).unwrap()).unwrap();
        g("r", &["update-index", "--add", "--cacheinfo", &format!("160000,{},xx/out", h.trim())]);
        let i = d.join("r/.git/index");
        let mut b = crate::nf::read(&i).unwrap();
        let at = b.windows(6).position(|w| w == b"xx/out").unwrap();
        b[at..at + 2].copy_from_slice(b"..");
        let n = b.len();
        b[n - 20..].fill(0);
        crate::nf::write(&i, b).unwrap();
        assert!(matches!(inner(&d.join("r")), Some(Err(_))));
        let said = drop_inner(&sh, b"t1");
        assert!(said.len() == 2 && d.join("out/.git").is_dir() && d.join("r/.git/index.from-gpt").is_file() && matches!(inner(&d.join("r")), Some(Ok(_))), "{said:?}");
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap();
        crate::nf::write(&i, "no index").unwrap();
        assert!(drop_inner(&sh, b"t1")[0].contains("index") && inner_file(&sh, b"t1").exists(), "said, and looked at again");
        crate::nf::remove_file(&i).unwrap();
        // where its role works, not the cell's folder: one in no index too; a worktree of a repo that was there stays, one that
        // says so and has its settings elsewhere does not
        forget(&sh, b"t1");
        for x in ["src/k/crates", "src/k/old", "cell", "conf"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
        }
        crate::nf::write(d.join("conf/office.conf"), format!("fence.repos={0}/src\nfence.work.x={0}/src/k\n", d.display())).unwrap();
        let sh = Sh::new(d.join("conf")); // (it reads office.conf once)
        for x in ["src/k", "src/k/old"] {
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        keep_inner(&sh, b"t1", b"x", &d.join("cell")).unwrap();
        g("src/k/crates", &["init", "-q"]);
        g("src/k", &["worktree", "add", "-q", "../../cell/wt", "-b", "wt"]);
        g("src/k", &["worktree", "add", "-q", "../../cell/bad", "-b", "bad"]);
        crate::nf::write(d.join("src/k/.git/worktrees/bad/commondir"), pb(&d.join("out/.git"))).unwrap();
        crate::nf::create_dir_all(d.join("cell/1/2/3/4/5/6")).unwrap();
        g("cell/1/2/3/4/5/6", &["init", "-q", "--bare", "b.git"]);
        let said = drop_inner(&sh, b"t1").join("\n");
        let there = |x: &str| d.join(x).symlink_metadata().is_ok();
        assert!(!there("src/k/crates/.git") && there("src/k/crates/.git.from-gpt") && !there("cell/bad/.git") && there("cell/1/2/3/4/5/6/b.git/HEAD.from-gpt"), "{said}");
        assert!(there("cell/wt/.git") && there("src/k/old/.git") && there("src/k/.git/HEAD") && said.lines().count() == 4 && said.contains("cell/wt 是另外開的工作樹"), "{said}");
        assert!(!inner_file(&sh, b"t1").exists());
        // (a worktree made there that is not what it says: a blank at the end is a folder of its own to git, and not to a careless
        // reader; what is in the index of one that stays is looked at too, wherever it is, and what that one keeps)
        keep_inner(&sh, b"t1", b"x", &d.join("cell")).unwrap();
        for x in ["s1", "s2", "ok", "up"] {
            g("src/k", &["worktree", "add", "-q", &format!("../../cell/{x}"), "-b", x]);
        }
        let wt = d.join("src/k/.git/worktrees");
        crate::nf::write(d.join("cell/s1/.git"), cat(&[b"gitdir: ", &pb(&wt.join("s1 ")), b"\n"])).unwrap();
        crate::nf::write(wt.join("s2/commondir"), "../.. \n").unwrap();
        let deep = format!("cell/ok/{}", (1..15).map(|i| i.to_string()).collect::<Vec<_>>().join("/"));
        for x in ["cell/ok/target/x", &deep] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        g("src/k", &["worktree", "add", "-q", "../../cell/ok/target/w", "-b", "tw"]);
        crate::nf::create_dir_all(d.join("cell/ok/target/w/Pods/y")).unwrap();
        g("cell/ok/target/w/Pods/y", &["init", "-q"]);
        g("cell/ok/target/w/Pods/y", &["commit", "-q", "--allow-empty", "-m", "a"]);
        g("cell/ok/target/w", &["add", "-f", "Pods/y"]);
        for x in ["target/x", "target/w", &deep["cell/ok/".len()..]] {
            g("cell/ok", &["add", "-f", x]);
        }
        g("cell/up", &["update-index", "--add", "--cacheinfo", &format!("160000,{},xx/out", h.trim())]);
        let i = wt.join("up/index");
        let mut b = crate::nf::read(&i).unwrap();
        let at = b.windows(6).position(|w| w == b"xx/out").unwrap();
        b[at..at + 2].copy_from_slice(b"..");
        let n = b.len();
        b[n - 20..].fill(0);
        crate::nf::write(&i, b).unwrap();
        let said = drop_inner(&sh, b"t1").join("\n");
        let left_: Vec<&str> = ["cell/s1/.git", "cell/s2/.git", "cell/ok/target/x/.git", &format!("{deep}/.git"), "cell/ok/target/w/Pods/y/.git"].into_iter().filter(|x| there(x)).map(|x| x.to_string().leak() as &str).collect();
        assert!(left_.is_empty(), "{left_:?}\n{said}");
        assert!(["cell/ok/.git", "cell/ok/target/w/.git", "cell/up/.git", "cell/wt/.git", "src/k/.git/worktrees/up/index.from-gpt"].iter().all(|x| there(x)), "{said}");
        // (what git takes for a repo and one looking for a plain one would not; a link there to a repo somewhere else)
        let ln = |to: &str, at: &str| std::os::unix::fs::symlink(d.join(to), d.join(at)).unwrap();
        crate::nf::create_dir_all(d.join("cell/l")).unwrap();
        ln("out", "cell/l/was");
        ln("out", "cell/l/moved");
        keep_inner(&sh, b"t1", b"x", &d.join("cell")).unwrap();
        for x in ["cell/a1/objects", "cell/a1/refs/heads", "cell/a2", "away/in"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
        }
        std::os::unix::fs::symlink("refs/heads/none", d.join("cell/a1/HEAD")).unwrap();
        for x in ["HEAD", "objects", "refs"] {
            crate::nf::write(d.join("cell/a2").join(x), "ref: refs/heads/main\n").unwrap();
        }
        g("away", &["init", "-q"]);
        crate::nf::remove_file(d.join("cell/l/moved")).unwrap();
        for (to, at) in [("away", "cell/l/new"), ("away/in", "cell/l/below"), ("away", "cell/l/moved"), ("away", "cell/l/node_modules"), ("src/k", "cell/l/own"), ("conf", "cell/l/none")] {
            ln(to, at);
        }
        let said = drop_inner(&sh, b"t1").join("\n");
        let left_: Vec<&str> = ["cell/a1/HEAD", "cell/a2/HEAD", "cell/l/new", "cell/l/below", "cell/l/moved"].into_iter().filter(|x| there(x)).collect();
        assert!(left_.is_empty(), "{left_:?}\n{said}");
        assert!(["cell/l/was", "cell/l/own", "cell/l/none.from-gpt", "cell/l/node_modules", "cell/a1/HEAD.from-gpt", "cell/l/new.from-gpt"].iter().all(|x| there(x)) && said.contains("l/node_modules 是 GPT 開的連結") && !said.contains("l/was") && !said.contains("l/own"), "{said}");
        // (one in a bare one; one below where a link goes, or that is not there yet; one by the name kit gives those it renamed, one
        // in the .git of one it renames)
        keep_inner(&sh, b"t1", b"x", &d.join("cell")).unwrap();
        for x in ["cell/b/sub", "x/in", "cell/.git.from-gpt/y", "cell/.git.from-gpt-7"] {
            crate::nf::create_dir_all(d.join(x)).unwrap();
        }
        g("cell/b", &["init", "-q", "--bare", "."]);
        for x in ["cell/b/sub", "x/in", "cell/.git.from-gpt/y"] {
            g(x, &["init", "-q"]);
        }
        g("cell/.git.from-gpt-7", &["init", "-q", "--bare", "."]);
        crate::nf::create_dir_all(d.join("cell/b/sub/.git/z")).unwrap();
        g("cell/b/sub/.git/z", &["init", "-q"]);
        for (to, at) in [("x", "cell/l/up"), ("later", "cell/l/later"), ("cell/l", "cell/l/in"), ("cell/soon", "cell/l/soon")] {
            ln(to, at);
        }
        // (in one of its folders, where nothing was looked at: what a build makes, a git's own, too far down; where it goes not told)
        crate::nf::create_dir_all(d.join("cell/l/node_modules.d/node_modules")).unwrap();
        ln("nowhere/yet", "cell/l/node_modules.d/node_modules/z");
        for (to, at) in [("cell/ok/target/x", "cell/l/skip"), ("cell/b/sub/.git/z", "cell/l/git"), (&deep, "cell/l/deep"), ("cell/l/node_modules.d/node_modules/z", "cell/l/two")] {
            ln(to, at);
        }
        std::os::unix::fs::symlink("none/../../../x", d.join("cell/l/dots")).unwrap();
        let said = drop_inner(&sh, b"t1");
        assert_eq!(said.iter().collect::<std::collections::HashSet<_>>().len(), said.len(), "each said once: {said:?}");
        let said = said.join("\n");
        let left_: Vec<&str> = ["cell/l/skip", "cell/l/git", "cell/l/deep", "cell/l/two", "cell/l/dots"].into_iter().filter(|x| there(x)).collect();
        assert!(left_.is_empty(), "{left_:?}\n{said}");
        assert!(all_in(&d.join("cell")).0.iter().all(|x| ["cell", "cell/wt", "cell/up", "cell/ok"].iter().any(|k| *x == d.join(k))), "{:?}\n{said}", all_in(&d.join("cell")).0);
        let left_: Vec<&str> = ["cell/b/HEAD", "cell/b/sub/.git", "cell/.git.from-gpt/y/.git", "cell/.git.from-gpt-7/HEAD", "cell/l/up", "cell/l/later"].into_iter().filter(|x| there(x)).collect();
        assert!(left_.is_empty() && there("cell/l/in") && there("cell/l/soon") && there("x/in/.git"), "{left_:?}\n{said}");
        // (what git would run out of the folder itself)
        let (o, h) = (d.join("o"), d.clone());
        crate::nf::create_dir_all(&o).unwrap();
        g("o", &["init", "-q"]);
        let own = [o.clone()];
        let ask = |k: &str, v: &str| {
            g("o", &["config", k, v]);
            let x = runs(&o, &own, &h);
            g("o", &["config", "--unset", k]);
            x
        };
        let inside = o.join("tools/x").display().to_string();
        for (k, v) in [("core.hooksPath", ".husky"), ("credential.helper", "tools/x"), ("pager.log", "./p"), ("interactive.diffFilter", "tools/x"), ("core.hooksPath", &inside), ("core.hooksPath", "/x/../o"), ("core.fsmonitor", "./w"), ("core.fsmonitor", &inside), ("filter.a.b.clean", "sh tools"), ("filter.a.process", "python3 -m x"), ("filter.a.smudge", "npx y"), ("diff.p.textconv", "env ./t"), ("diff.external", "$(git rev-parse --show-toplevel)/t"), ("merge.m.driver", "a --by=tools/m %O"), ("core.sshCommand", "ssh -F .ssh")] {
            assert!(ask(k, v).is_err_and(|e| e.contains("不換") && e.contains(v)), "{k}={v}");
        }
        for (k, v) in [("core.hooksPath", "/dev/null"), ("credential.helper", "osxkeychain"), ("pager.log", "false"), ("core.fsmonitor", "true"), ("filter.lfs.process", "git-lfs filter-process"), ("filter.lfs.clean", "git-lfs clean -- %f"), ("core.pager", "less -FRX"), ("merge.m.driver", "/usr/bin/true %O %A"), ("diff.p.textconv", "python3 /usr/lib/t.py x")] {
            assert_eq!(ask(k, v), Ok(vec![]), "{k}={v}");
        }
        assert_eq!(ask("core.sshCommand", "ssh -F ~/.config/k"), Ok(vec![h.join(".config/k")]));
        // (a worktree's own submodules)
        crate::nf::create_dir_all(d.join("r/.git/worktrees/w/modules/s")).unwrap();
        assert_eq!((miss("w", &["r/.git/worktrees/w/modules"]), miss("r", &["r/.git/worktrees/w/modules"])), (vec![], vec![]));
        // the repos in a cell's folder: found 4 down, not in a build's; a bare one, and a cell in it
        crate::nf::create_dir_all(d.join("c/1/2/3/4/5")).unwrap();
        crate::nf::create_dir_all(d.join("c/target/x")).unwrap();
        for x in ["c/1", "c/1/2/3/4", "c/1/2/3/4/5", "c/target/x"] {
            g(x, &["init", "-q"]);
        }
        g("c", &["init", "-q", "--bare", "b.git"]);
        std::os::unix::fs::symlink(d.join("r"), d.join("c/link")).unwrap();
        let mut v = Vec::new();
        assert!(repos(&d.join("c"), &mut 0, 4, &mut v, &mut vec![]));
        v.sort();
        assert_eq!(v, ["c/1", "c/1/2/3/4", "c/b.git"].map(|x| d.join(x)));
        assert_eq!(miss("c/b.git", &["c/b.git/config", "c/b.git/hooks"]), [""; 0], "{:?}", has("c/b.git"));
        // a worktree left alone: only a worktree, only an old one
        assert_eq!((left(&d.join("w")), left(&d.join("r"))), (None, None));
        for x in ["HEAD", "index", "logs/HEAD"] {
            let f = crate::nf::File::options().append(true).open(d.join("r/.git/worktrees/w").join(x)).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400)).unwrap();
        }
        assert_eq!(left(&d.join("w")), Some(d.join("r/.git/worktrees/w")));
        assert_eq!((real(&d.join("c/link/x/y")), real(&d.join("c/link"))), (Some(d.join("r/x/y")), Some(d.join("r"))));
        crate::nf::write(d.join("no/.git"), "gitdir: /nowhere\n").unwrap();
        assert!(git(&d.join("no")).is_err(), "a .git git cannot read");
        crate::nf::remove_dir_all(&d).unwrap();
    }
    /// a line it cannot say is no line left out
    #[test]
    fn a_line_it_cannot_say() {
        for r in ["Read", "WebFetch", "Read(**/.env)", "Read(~/a*/x)", "Read(x)", "Read(~/../x)", "Bash(cat ~/.ssh/*)", "Bash(rm *)", "Bash()", "WebFetch(domain:x)", "Read(~/a\"b)", "mcp__x__y"] {
            assert!(of(&v(&[r]), b"/h", &[]).is_err(), "{r}");
        }
        assert!(of(&v(&["Read(~/.ssh/**)", "Bash(cat ~/.sshx/*)"]), b"/h", &[]).is_err());
    }
    #[test]
    fn names() {
        let n = |x: &str| named(x.as_bytes(), b"/h").map(|x| s(&x));
        assert_eq!(n("~/Library/Application Support/x/key").as_deref(), Some("/h/Library/Application Support/x/key"));
        assert_eq!(n("/c/tabs/*/run/mcp.json").as_deref(), Some("/c/tabs/*/run/mcp.json"));
        // (all of a folder: the folder, or give() would not know a file in it)
        for x in ["~/a", "~/a/", "~/a/*", "~/a/**", "~/a/*/**"] {
            assert_eq!(n(x).as_deref(), Some("/h/a"), "{x}");
        }
        for x in ["x", "~/a*/b", "~/../b", "~/a\"b", "", "~/**", "/**", "~/a/**/b"] {
            assert_eq!(n(x), None, "{x}");
        }
        for (k, y) in [("A_LOGIN_TOKEN", true), ("X_API_KEY", true), ("SOME_KEY", true), ("PATH", false), ("HC_TERMINAL_ID", false), ("KIT_TAB", false), ("HOME", false)] {
            assert_eq!(secret_env(k), y, "{k}");
        }
    }
    #[test]
    fn servers() {
        let o = |d: &str| others_off(d.as_bytes(), &v(&["ping"])).map(|x| x.iter().filter(|x| *x != b"-c").map(|x| s(x)).collect::<Vec<_>>());
        assert_eq!(o("a=1\n[mcp_servers.ping]\n[mcp_servers.files]\ncommand=\"x\"\n[mcp_servers.files.env]\nA=\"1\"\n[plugins.\"x@y\"]\n"), Ok(vec!["mcp_servers.files.enabled=false".into()]));
        for d in ["mcp_servers = {}\n", "[mcp_servers]\n", "[mcp_servers.\"a b\"]\n", "[ mcp_servers.x ]\n"] {
            assert!(o(d).is_err(), "{d}");
        }
    }
}
