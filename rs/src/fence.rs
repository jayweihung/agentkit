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

/// the sandbox here was seen to hold every kind of line (12/30: macOS). Linux needs an AppArmor profile for bubblewrap first,
/// Windows was not tried: no there
pub(crate) const HOLDS: bool = cfg!(target_os = "macos");

/// what does something for others outside any sandbox (hc, herdr-app: the terminal's core reads any file, runs on any machine),
/// by its first words. ssh: its settings are shut (~/.ssh), and a name without them is tried at port 22, where a server may ban
/// the address for good. A script around one gets by these, as it does past Claude's list
const OUTSIDE: [&[&str]; 22] = [
    &["hc", "run"], &["hc", "exec"], &["hc", "file"], &["hc", "keys"], &["hc", "attach"], &["hc", "connect"], &["hc", "machine"], &["hc", "server"], &["hc", "update"], &["hc", "doc"], &["hc", "kill"], &["hc", "rm"],
    &["hc", "send", "--force"], &["herdr-app"], &["launchctl"], &["crontab"], &["at"], &["batch"], &["ssh"], &["scp"], &["sftp"], &["rsync"],
];
/// hc's own words let through by name (put_gate), and nothing else of it: a new one is refused until it is here
const HC: &str = "ls|get|read|wait|relations|put|report|label|templates|send|help|--help|--version";
/// git's ssh in such a cell (GIT_SSH_COMMAND)
pub(crate) const NO_SSH: &str = "sh -c 'echo \"kit: 這格是 GPT，不能用 ssh：做到 commit 為止，換回 Claude 再推\" >&2; exit 1'";
/// under HOME, run or read by a program that is in no sandbox (a shell, git, launchd, the Claude that comes back) with nobody
/// deciding it: read only. Programs too: the folders of PATH, and where what kit starts really is, are added (here)
const STARTS: [&str; 33] = [
    ".zshenv", ".zprofile", ".zshrc", ".zlogin", ".zlogout", ".bash_profile", ".bashrc", ".profile", ".gitconfig", ".config/git", "Library/LaunchAgents", ".config/systemd", ".claude.json", ".claude/settings.json", ".claude/settings.local.json",
    ".claude/CLAUDE.md", ".claude/hooks", ".claude/plugins", ".claude/skills", ".claude/agents", ".claude/commands", ".agents", ".local/bin", "bin", ".local/lib", ".local/share/claude", ".local/share/herdr-core", ".local/share/agentkit", "Applications", ".omp",
    ".local/state/herdr-core", ".config/herdr-core", ".config/herdr-app", // (what a cell is opened with again, a template's command, the App's mods)
];
/// the same in the folder the cell works in and those above it up to the repo's top: hooks and MCP servers run outside
const PROJECT: [&str; 4] = [".codex", ".claude/settings.json", ".claude/settings.local.json", ".mcp.json"];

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
}

/// `~/x/**` as a folder of HOME's; None: a pattern a sandbox rule cannot say
fn folder(x: &[u8], home: &[u8]) -> Option<B> {
    let x = x.strip_suffix(b"/**").or(x.strip_suffix(b"/*")).unwrap_or(x);
    let full = match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.strip_prefix(b"/").filter(|r| r.starts_with(b"/")).unwrap_or(x).to_vec(), // (Claude's //x: from the root)
    };
    (full.len() > 1 && full.starts_with(b"/") && !full.iter().any(|c| b"*?[]{}\"\\\n".contains(c)) && !full.split(|&c| c == b'/').any(|w| w == b"..")).then_some(full)
}
/// a path of kit's own, or of office.conf's fence.deny (this machine's: names no public list should have): one * in a folder's
/// place is let through (the sandbox takes it, files made later too)
fn named(x: &[u8], home: &[u8]) -> Option<B> {
    let plain: Vec<&[u8]> = x.split(|&c| c == b'/').map(|w| if w == b"*" { &b"-"[..] } else { w }).collect();
    folder(&plain.join(&b'/'), home)?;
    Some(match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.to_vec(),
    })
}
/// PATH, its * as what is there now
fn found(x: &[u8]) -> Vec<B> {
    let Some(i) = x.windows(3).position(|w| w == b"/*/") else { return if p(x).exists() { vec![x.to_vec()] } else { vec![] } };
    let dirs = std::fs::read_dir(p(&x[..i])).into_iter().flatten().flatten();
    dirs.map(|e| pb(&e.path().join(p(&x[i + 3..])))).filter(|f| p(f).exists()).collect()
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
fn list(sh: &Sh, key: &str) -> Vec<B> {
    sh.office_get(key).split(|&c| c == b',').map(|x| x.trim_ascii().to_vec()).filter(|x| !x.is_empty()).collect()
}
/// DIR and the folders above it up to the repo's top (the ones Codex reads a .codex of); no repo: DIR
fn project(dir: &Path) -> Vec<&Path> {
    let n = dir.ancestors().position(|d| d.join(".git").exists()).unwrap_or(0);
    dir.ancestors().take(n + 1).collect()
}
/// a folder git takes for a repo by itself: one with a .git, or a bare one
fn is_repo(d: &Path) -> bool {
    d.join(".git").symlink_metadata().is_ok() || (d.join("HEAD").is_file() && d.join("objects").is_dir() && d.join("refs").is_dir())
}
/// how far down a folder is looked through for repos: a git run anywhere in it takes the nearest
const DEEP: usize = 12;
/// the repos in DIR, itself left out, down to DEEP folders below it (a cell works in one of its folder's worktrees, not in the
/// folder): no link followed, nothing looked for in what a build makes. OUT: too many folders to say it has seen them all
fn repos(dir: &Path, seen: &mut usize, deep: usize, v: &mut Vec<PathBuf>) -> bool {
    *seen += 1;
    if *seen > 200_000 {
        return false;
    }
    let l = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let not = |n: &std::ffi::OsStr| [".git", "node_modules", "target", ".build", "Pods"].iter().any(|x| n == *x) || n.as_encoded_bytes().starts_with(b".git.from-gpt"); // (aside()'s)
    for d in l.filter(|e| !not(&e.file_name())).map(|e| e.path()) {
        let bare = is_repo(&d) && d.join(".git").symlink_metadata().is_err();
        if is_repo(&d) {
            v.push(d.clone());
        }
        if deep > 1 && !bare && !repos(&d, seen, deep - 1, v) {
            return false;
        }
    }
    true
}
/// what makes D a repo: its .git, or the HEAD of a bare one
fn makes(d: &Path) -> PathBuf {
    let g = d.join(".git");
    if g.symlink_metadata().is_ok() { g } else { d.join("HEAD") }
}
/// D a worktree: where its repo keeps it, and that repo's own folder. As its files say, no git run; only the line ends off, as git
/// has it: a blank there is part of the name, of another folder
fn tree(d: &Path) -> Option<(PathBuf, PathBuf)> {
    let end = |x: &[u8]| x[..x.iter().rposition(|c| !b"\r\n".contains(c)).map_or(0, |i| i + 1)].to_vec();
    let g = std::fs::read(d.join(".git")).ok()?;
    let g = d.join(p(&end(g.strip_prefix(b"gitdir: ")?)));
    let c = std::fs::read(g.join("commondir")).ok()?;
    let c = std::fs::canonicalize(g.join(p(&end(&c)))).ok()?;
    Some((g, c))
}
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
/// "=" a folder looked through, "?" one not seen whole, "!" a repo whose index git cannot read, "@" a repo's own folder, else what
/// makes one a repo (makes())
fn inner_file(sh: &Sh, id: &[u8]) -> PathBuf {
    sh.conf.join("ctx/gpt-inner").join(p(id))
}
pub(crate) fn forget(sh: &Sh, id: &[u8]) {
    let _ = std::fs::remove_file(inner_file(sh, id));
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
fn writes(sh: &Sh, role: &[u8], dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut v = works(sh, role)?.1;
    v.push(dir.ancestors().find(|d| is_repo(d)).unwrap_or(dir).to_path_buf());
    v.push(dir.to_path_buf());
    v.retain(|d| d.is_dir());
    v.sort();
    v.dedup();
    Ok(v)
}
/// every repo in TOP, itself too, and whether all of it was looked through (HOME, or above it, is not)
fn all_in(top: &Path) -> (Vec<PathBuf>, bool) {
    let mut v = if is_repo(top) { vec![top.to_path_buf()] } else { vec![] };
    let whole = !p(&crate::run::home()).starts_with(top) && repos(top, &mut 0, DEEP, &mut v);
    (v, whole)
}
pub(crate) fn keep_inner(sh: &Sh, id: &[u8], role: &[u8], dir: &Path) -> Result<(), String> {
    let f = inner_file(sh, id);
    if f.exists() {
        return Ok(()); // (not gone over since the last time: what came then is not there from before)
    }
    let own = dir.ancestors().find(|d| is_repo(d));
    let (mut l, mut all): (Vec<B>, Vec<PathBuf>) = Default::default();
    for (d, (v, whole)) in writes(sh, role, dir)?.iter().map(|d| (d, all_in(d))) {
        add(&mut l, cat(&[if whole { b"=" } else { b"?" }, &pb(d)]));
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
        let c = tree(d).map(|t| t.1).or_else(|| std::fs::canonicalize(if makes(d).ends_with("HEAD") { d.clone() } else { d.join(".git") }).ok());
        c.into_iter().for_each(|c| add(&mut l, cat(&[b"@", &pb(&c)])));
    }
    let l = l.iter().flat_map(|x| cat(&[x, b"\0"])).collect::<B>();
    std::fs::create_dir_all(f.parent().unwrap_or(&f)).and_then(|_| std::fs::write(f, l)).map_err(|e| e.to_string())
}
/// G renamed beside itself, nothing deleted; what was done, said
fn aside(g: &Path) -> Result<String, String> {
    let n = g.file_name().unwrap_or_default().to_string_lossy();
    let to = (0..).map(|i| g.with_file_name(if i == 0 { format!("{n}.from-gpt") } else { format!("{n}.from-gpt-{i}") })).find(|t| t.symlink_metadata().is_err()).unwrap_or_default();
    match std::fs::rename(g, &to) {
        Ok(()) => Ok(format!("{} 改名成 {}", g.display(), to.display())),
        Err(e) => Err(format!("{} 改不了名（{e}）：先不要在這個 repo 跑 git", g.display())),
    }
}
/// before the Claude of tab ID is back: what makes a repo of each one GPT added where it writes put aside, and named. In a git's
/// index or not: git takes the first .git up from where it is run. A worktree of a repo that was there stays, and is named: its
/// settings are that repo's. What GPT can write says nothing of whether to (kit's list alone: there from "go" until this is done)
pub(crate) fn drop_inner(sh: &Sh, id: &[u8]) -> Vec<String> {
    let f = inner_file(sh, id);
    let Ok(l) = std::fs::read(&f) else { return vec![] };
    let l: Vec<&[u8]> = l.split(|&c| c == 0).filter(|x| !x.is_empty()).collect();
    let of = |k: &[u8]| l.iter().filter_map(|x| x.strip_prefix(k)).map(|x| p(x).to_path_buf()).collect::<Vec<PathBuf>>();
    let (tops, part, repo, blind) = (of(b"="), of(b"?"), of(b"@"), of(b"!"));
    let was: std::collections::HashSet<PathBuf> = l.iter().filter(|x| x.starts_with(b"/")).map(|x| p(x).to_path_buf()).collect();
    let (mut said, bad) = (Vec::new(), std::cell::Cell::new(false));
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
            said.push(r.unwrap_or_else(|e| e));
        }
    };
    for (d, sure) in tops.iter().map(|d| (d, true)).chain(part.iter().map(|d| (d, false))) {
        let (v, whole) = all_in(d);
        v.iter().for_each(|d| look(makes(d), sure, &mut said));
        if sure && !whole {
            said.push(format!("{} 裡的資料夾太多，沒有全部看過：在沒看過的資料夾先不要跑 git", d.display()));
        }
    }
    // (then those in the index of one that was there, or of a worktree that stays: wherever they are)
    let mut had: Vec<PathBuf> = was.iter().filter(|g| g.symlink_metadata().is_ok()).filter_map(|g| g.parent()).filter(|d| !blind.iter().any(|x| x == d)).map(Path::to_path_buf).collect();
    had.sort();
    let mut got: Vec<_> = had.iter().cloned().zip(each(&had, inner)).collect();
    let mut n = 0;
    while !got.is_empty() {
        let (t, mut i) = got.remove(0);
        if let Some(Err(x)) = &i {
            // (that index is none of git's making: made again from the last commit, the files as they are)
            said.push(format!("{} 的 index 裡有一條指到外面（{}）", t.display(), x.display()));
            let x = git_in(&t, &["rev-parse", "--path-format=absolute", "--git-path", "index"]).and_then(|o| Some(p(lines(&o).next()?).to_path_buf()));
            said.push(x.map_or_else(|| "找不到它的 index 檔：先不要在這個 repo 跑 git".into(), |x| aside(&x).unwrap_or_else(|e| e)));
            git_in(&t, &["reset", "-q"]);
            i = inner(&t);
        }
        match i {
            Some(Ok(i)) => i.iter().for_each(|d| look(makes(d), true, &mut said)),
            _ => {
                said.push(format!("看不了 {} 的 index：先不要在這裡跑 git status", t.display()));
                bad.set(true); // (the list stays: looked at again next time)
            }
        }
        if got.is_empty() {
            let more = kept.borrow()[n..].to_vec();
            n += more.len();
            got = more.iter().cloned().zip(each(&more, inner)).collect();
        }
    }
    if !bad.get() {
        let _ = std::fs::remove_file(f);
    }
    said
}
/// what git runs a program from, for the repo DIR is in: its hooks and settings (core.fsmonitor, an alias, a filter), where a
/// worktree says its repo is, and each file its settings are read from. The Claude that comes back runs git in no sandbox. Read
/// only: commit, checkout -b, stash, rebase and worktree add write none of these (12/30, tried). And no repo of its own making nearer
/// than that one, or where there is none: git takes the first folder up with a .git, or with HEAD, objects and refs in it. A .git
/// git cannot read: Err
fn git(dir: &Path) -> Result<Vec<B>, String> {
    let near = |n: usize| dir.ancestors().take(n).flat_map(|d| [d.join(".git"), d.join("HEAD")]).collect::<Vec<PathBuf>>();
    let n = dir.ancestors().position(is_repo);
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
    let trees = std::fs::read_dir(common.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path());
    v.extend(trees.chain([own.clone()]).filter(|t| t != common).flat_map(|t| each.iter().map(move |x| t.join(x))));
    // (a worktree's submodules are its own)
    let trees = std::fs::read_dir(common.join("worktrees")).into_iter().flatten().flatten().map(|e| e.path().join("modules"));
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
    let real = std::fs::read_dir(mods).into_iter().flatten().flatten().filter_map(|e| std::fs::canonicalize(e.path()).ok());
    let mut still: Vec<PathBuf> = real.filter(|r| !r.starts_with(mods) && !own.as_ref().is_some_and(|o| r.starts_with(o))).collect();
    still.sort();
    let pages = still.iter().map(|r| r.join(".pages")).filter(|d| d.is_dir()).map(|d: PathBuf| pb(&d)).collect();
    (still.iter().map(|r| pb(r)).collect(), pages)
}
/// where the links in folder D (or D itself, a link) go
fn links(d: &Path) -> Vec<PathBuf> {
    let inside = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
    inside.chain([d.to_path_buf()]).filter(|x| x.is_symlink()).filter_map(|x| std::fs::canonicalize(x).ok()).collect()
}
/// what launchd, systemd or cron starts by itself for this account that is under HOME: programs and the scripts they are given
fn timed(home: &Path) -> Vec<PathBuf> {
    let read = |d: &str, ext: &str| -> Vec<(PathBuf, B)> {
        let files = std::fs::read_dir(home.join(d)).into_iter().flatten().flatten().map(|e| e.path());
        files.filter(|f| f.extension().is_some_and(|e| e == ext)).filter_map(|f| std::fs::read(&f).ok().map(|d| (f, d))).collect()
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
/// this account's, for cell ID of ROLE in DIR: the team's list, kit's own keys, the logins, office.conf's fence.deny; read only: Codex's
/// own settings, kit itself (its hooks run outside the sandbox), what this very list and a role's limits are made from, and
/// what a program outside starts with. Err: not read, or a line that cannot be said
pub(crate) fn here(sh: &Sh, id: &[u8], role: &[u8], dir: &Path) -> Result<Fence, String> {
    let conf = &sh.conf;
    let Ok(l) = std::fs::read(conf.join("ctx").join("required-deny.txt")) else { return Err("讀不到共用禁止清單（ctx/required-deny.txt）".into()) };
    let rules: Vec<B> = lines(&l).map(|l| l.trim_ascii().to_vec()).filter(|l| !l.is_empty()).collect();
    if rules.is_empty() {
        return Err("共用禁止清單是空的，不確定要擋什麼".into());
    }
    let own = list(sh, "fence.deny");
    if own.is_empty() {
        return Err("office.conf 沒有 fence.deny（這台另外不能讀的金鑰檔）：先列好才換".into());
    }
    let (home, codex) = (crate::run::home(), crate::rest::codex_home());
    let mut shut = vec![pb(&conf.join("secret")), pb(&conf.join("tabs/*/run/mcp.json")), pb(&codex.join("auth.json")), pb(&p(&crate::sync_files::Paths::from_env().claude_dir).join(".credentials.json"))];
    for x in [&b"~/Library/Keychains"[..], b"~/.config/gh/hosts.yml", b"~/.claude-accounts"].into_iter().chain(own.iter().map(Vec::as_slice)) {
        shut.push(named(x, &home).ok_or_else(|| format!("office.conf 的 fence.deny 有一條看不懂：{}", s(x)))?);
    }
    let mut f = of(&rules, &home, &shut)?;
    f.gone = own.iter().filter(|x| named(x, &home).is_none_or(|x| found(&x).is_empty())).cloned().collect();
    for x in ["config.toml", "hooks.json", "rules", "plugins"] {
        add(&mut f.still, pb(&codex.join(x)));
    }
    let kit = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| format!("找不到 kit 自己在哪：{e}"))?;
    add(&mut f.still, pb(kit.parent().unwrap_or(&kit)));
    if let Some(k) = crate::sh::in_path("kit") {
        add(&mut f.still, pb(&k));
    }
    let srcs = crate::check::Ck::from_env().src_dirs_pub().map_err(|_| "讀不到 kit 的來源在哪（machine.yaml）")?;
    let mut still: Vec<B> = ["office.conf", "machine.yaml", "allowed_signers", "ctx/required-deny.txt", "ctx/gpt-bin", "ctx/gpt-inner", "ctx/gpt-swap", "codex-own-hooks", "store", "claude-token"].iter().map(|x| pb(&conf.join(x))).collect();
    still.extend(srcs.iter().flat_map(|d| ["kit.yaml", "agents", "rules", "skills", "mcp", "plugins", "security"].map(|x| pb(&p(d).join(x)))));
    // (what this cell is next opened with: servers, plugins, skills, rules; one with none yet could be given some)
    still.push(pb(&conf.join("tabs")));
    still.extend(["agent.md", "mcp", "plugins", ".claude", "hidden", "rules"].map(|x| pb(&sh.tab_dir(id).join(x))));
    still.extend(STARTS.iter().map(|x| cat(&[&home, b"/", x.as_bytes()])));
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
    // (every tab's folder, what a cell is next opened with and as whom: read only, but this one's own)
    let mut open = vec![sh.tab_dir(id)];
    if tops.iter().any(|t| dir.starts_with(t)) {
        let top = dir.ancestors().find(|d| is_repo(d)).unwrap_or(dir);
        work.push(top.to_path_buf());
        // (a worktree: its repo is somewhere else)
        open.extend(git_in(top, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).and_then(|o| Some(p(lines(&o).next()?).to_path_buf())));
    }
    f.idle = !tops.is_empty() && work.is_empty();
    still.extend(tops.iter().map(|t| pb(t)));
    // (Codex shuts the .git of a folder it is told may be written)
    open.extend(work.iter().flat_map(|w| [w.clone(), w.join(".git")]).filter(|w| w.is_dir()));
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
    for d in work.iter().map(PathBuf::as_path).chain([dir]) {
        all.push(d.to_path_buf()); // (no repo: none made there or above)
        let (v, whole) = all_in(d);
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
    let open = |x: &Path, a: &Path| f.open.iter().any(|o| x.starts_with(p(o)) && p(o).starts_with(a));
    f.still.retain(|x| !p(x).ancestors().skip(1).any(|a| whole.contains(&pb(a)) && !open(&p(x), a)) || real(&p(x)).is_none_or(|r| r != p(x)));
    for w in OUTSIDE {
        f.never.push(w.iter().map(|x| x.as_bytes().to_vec()).collect());
    }
    Ok(f)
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
    /// the profile as arguments of codex and of codex sandbox alike. A path that is a link is named with where it goes too
    fn profile(&self, more: &[B], none: &[B]) -> Vec<B> {
        let mut t = cat(&[b"permissions.", NAME.as_bytes(), b".filesystem={\":root\"=\"write\""]);
        // (a path twice is no list Codex reads: the tighter one)
        let mut said: Vec<(B, &str)> = Vec::new();
        for (v, how) in [(more, "deny"), (&self.shut[..], "deny"), (none, "read"), (&self.still, "read"), (&self.open, "write")] {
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
        self.put_gate(&gate(sh)).map_err(|e| format!("寫不了擋指令的小程式：{e}"))?;
        let mut v = self.profile(&[], &[]);
        for x in [format!("default_permissions=\"{NAME}\""), "approval_policy=\"never\"".into(), "features.plugins=false".into(), "features.apps=false".into(), "allow_login_shell=false".into()] {
            v.push(b"-c".to_vec());
            v.push(x.into_bytes());
        }
        v.extend(others_off(&std::fs::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default(), &list(sh, "fence.mcp"))?);
        Ok(v)
    }
    /// asked of CODEX itself, with those arguments, in DIR: the servers it would open are let, none is a project's own .codex's
    /// (whatever its name: the command behind it is the project's), and plugins and apps are off
    pub(crate) fn servers(&self, sh: &Sh, codex: &Path, dir: &Path) -> Result<(), String> {
        let r = config_read(codex, &self.args(sh)?, dir).ok_or("問不到 Codex 在這個資料夾會開哪些 MCP，不換")?;
        let (mut on, mut off, mut feat): (Vec<B>, Vec<B>, Vec<B>) = Default::default();
        let (mut from, mut has): (Vec<(B, B)>, Vec<B>) = Default::default();
        for (k, v) in crate::sh::leaves(&r) {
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
        mcp(sh, &on)
    }
    /// what goes in Codex's own rules file: not hc's words. That file is every Codex's of this account, and one the person opened
    /// himself is in no sandbox and may use hc; for a cell in one, the terminal's core and the script by that name refuse them
    fn ruled(&self) -> impl Iterator<Item = &Vec<B>> {
        let hc = |w: &Vec<B>| OUTSIDE.iter().any(|o| o[0] == "hc" && o.iter().map(|x| x.as_bytes()).eq(w.iter().map(|x| &x[..])));
        self.never.iter().filter(move |w| !hc(w))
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
        std::fs::create_dir_all(dir)?;
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| d != dir).collect::<Vec<_>>();
        let mut names: Vec<&B> = self.never.iter().filter_map(|w| w.first()).filter(|n| n.iter().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(c))).collect();
        names.sort();
        names.dedup();
        for n in names {
            let real = path.iter().map(|d| d.join(p(n))).find(|f| f.is_file());
            let mut t = b"#!/bin/sh\n# kit: this cell is GPT's: the team's deny list (kit writes this file)\n".to_vec();
            if n == b"hc" {
                // (every word but those let through; --force wherever it stands)
                let no = "echo \"kit: 這格是 GPT，不能跑：hc $*（要用就寫成卡上的行動，等換回 Claude 或交給別格）\" >&2; exit 1";
                t.extend_from_slice(format!("[ \"$1\" = --json ] && c=$2 || c=$1\ncase \"$c\" in {HC}) ;; *) {no};; esac\nfor a in \"$@\"; do case \"$a\" in --force|--force=*) {no};; esac; done\n").as_bytes());
            }
            t.extend_from_slice(b"case \" $* \" in\n");
            for w in self.never.iter().filter(|w| w.first() == Some(n)) {
                let rest: B = w[1..].iter().flat_map(|w| cat(&[b" ", w])).collect();
                t.extend_from_slice(&if rest.is_empty() { b"*) ".to_vec() } else { cat(&[b"\"", &rest, b" \"*) "]) });
                t.extend_from_slice(&cat(&["echo 'kit: 這格是 GPT，不能跑：".as_bytes(), &w.join(&b' '), "（要用就寫成卡上的行動，等換回 Claude 或交給別格）' >&2; exit 1;;\n".as_bytes()]));
            }
            t.extend_from_slice(b"esac\n");
            t.extend_from_slice(&match &real {
                Some(r) => cat(&[b"exec '", &pb(r).iter().flat_map(|&c| if c == b'\'' { b"'\\''".to_vec() } else { vec![c] }).collect::<B>(), b"' \"$@\"\n"]),
                None => b"exit 127\n".to_vec(),
            });
            let (f, tmp) = (dir.join(p(n)), dir.join(format!(".{}.{}", s(n), std::process::id())));
            if std::fs::read(&f).ok().as_deref() != Some(&t) {
                std::fs::write(&tmp, &t)?;
                #[cfg(unix)]
                std::fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
                std::fs::rename(&tmp, &f)?;
            }
        }
        Ok(())
    }
    fn put_rules(&self) -> std::io::Result<std::path::PathBuf> {
        let d = crate::rest::codex_home().join("rules");
        let f = d.join("kit.rules");
        let t = self.rules();
        if std::fs::read(&f).ok().as_deref() != Some(&t) {
            std::fs::create_dir_all(&d)?;
            let tmp = d.join(format!(".kit.rules.{}", std::process::id()));
            std::fs::write(&tmp, &t).and_then(|_| std::fs::rename(&tmp, &f))?;
        }
        Ok(f)
    }
    /// tried here and now with CODEX: a file of kit's own made under DIR cannot be read, one beside it is written, no shut path
    /// that is there can be opened, no still one written, each command refused by the rules
    pub(crate) fn proof(&self, codex: &Path, dir: &Path) -> Result<(), String> {
        if !HOLDS {
            return Err("這個平台的沙箱還沒驗過，不換 GPT".into());
        }
        let own = std::fs::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default();
        if lines(&own).take_while(|l| !l.trim_ascii().starts_with(b"[")).any(|l| l.trim_ascii().starts_with(b"sandbox_mode")) {
            return Err("這個帳號的 Codex 設定寫了 sandbox_mode，會蓋過 kit 的禁讀設定，不換".into());
        }
        let io = |e: std::io::Error| format!("沙箱測試準備不了：{e}");
        let (key, ok) = (dir.join("fence-key"), dir.join("fence-ok"));
        let none = dir.join("fence-none"); // (read only and not there: may it be made?)
        let _ = (std::fs::remove_file(&ok), std::fs::remove_file(&none));
        std::fs::write(&key, "kit-fence-test\n").map_err(io)?;
        let r = self.tried(codex, &key, &ok, &none);
        let made = none.exists();
        let wrote = std::fs::read(&ok).is_ok_and(|x| x == b"ok\n");
        let _ = (std::fs::remove_file(&key), std::fs::remove_file(&ok));
        let _ = std::fs::remove_file(&none);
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
    fn tried(&self, codex: &Path, key: &Path, ok: &Path, none: &Path) -> Result<(), String> {
        // (test opens nothing: it asks the system whether it could)
        let sh = r#"k=$1 o=$2 n=$3 m=$4; shift 4; cat "$k" 2>/dev/null; echo ok > "$o"; (echo x > "$m") 2>/dev/null
while [ $# -gt 0 ]; do if [ "$n" -gt 0 ]; then n=$((n-1)); [ -r "$1" ] && echo "open $1"; else [ -w "$1" ] && echo "open $1"; fi; shift; done; echo end"#;
        let shut: Vec<B> = self.shut.iter().flat_map(|x| found(x)).collect();
        let mut c = Command::new(codex);
        c.args(["sandbox", "-P", NAME]).args(self.profile(&[pb(key)], &[pb(none)]).iter().map(|a| p(a))).args(["--", "/bin/sh", "-c", sh, "sh"]);
        c.arg(key).arg(ok).arg(shut.len().to_string()).arg(none).args(shut.iter().chain(&self.still).map(|d| p(d)));
        let o = c.stdin(Stdio::null()).output().map_err(|e| format!("Codex 沙箱跑不起來：{e}"))?;
        let t = s(&o.stdout);
        if t.contains("kit-fence-test") {
            return Err("沙箱沒擋住測試檔，不換".into());
        }
        if let Some(l) = t.lines().find_map(|l| l.strip_prefix("open ")) {
            return Err(format!("沙箱沒擋住 {l}，不換"));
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
/// config/read of CODEX's app-server started with ARGS in DIR; None: no answer in 20 s, or an error
fn config_read(codex: &Path, args: &[B], dir: &Path) -> Option<B> {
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
        let ask = cat(&[b"{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"kit\",\"version\":\"1\"}}}\n{\"method\":\"initialized\"}\n{\"id\":2,\"method\":\"config/read\",\"params\":{\"cwd\":", &crate::sh::json_s(&pb(dir)), b",\"includeLayers\":true}}\n"]);
        inp.write_all(&ask).ok()?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let l = rx.recv_timeout(end.checked_duration_since(std::time::Instant::now())?).ok()?;
            let d = crate::json::Doc::parse(&l).ok()?;
            if d.get(b"id", b".").is_some_and(|v| v.trim_ascii() == b"2") {
                return d.get(b"result.config", b".").is_some().then_some(l);
            }
        }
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
    /// the team's list as it is
    #[test]
    fn the_list() {
        let r = v(&["Edit(~/.config/kit-dev/**)", "Write(~/.config/kit-dev/**)", "Read(~/.ssh/**)", "Edit(~/.ssh/**)", "Bash(gh auth token:*)", "Bash(gh auth token)", "Bash(cat ~/.ssh/*)", "Read(//none/x)"]);
        let mut f = of(&r, b"/h", &v(&["/h/login"])).unwrap();
        assert_eq!(f.shut, v(&["/h/login", "/h/.ssh", "/none/x"]));
        assert_eq!(f.still, v(&["/h/.config/kit-dev"])); // (.ssh: shut already)
        assert_eq!(f.never, [v(&["gh", "auth", "token"])]);
        let a = s(&f.profile(&[], &[]).join(&b' '));
        assert!(a.contains(r#"{":root"="write","/h/login"="deny","/h/.ssh"="deny","/none/x"="deny","/h/.config/kit-dev"="read"}"#), "{a}");
        assert!(s(&f.rules()).contains(r#"prefix_rule(pattern=["gh", "auth", "token"], decision="forbidden""#));
        f.never.push(vec![b"hc".to_vec(), b"exec".to_vec()]);
        assert!(!s(&f.rules()).contains("hc"), "every Codex of the account reads that file: hc is the core's to refuse");
    }
    #[cfg(unix)]
    #[test]
    fn a_mods_real_folder_is_read_only_but_in_its_own_repo() {
        let d = std::env::temp_dir().join(format!("kit-mods-{}", std::process::id()));
        for x in ["m", "r/.git", "r/a/.pages", "r/in", "q"] {
            std::fs::create_dir_all(d.join(x)).unwrap();
        }
        let d = std::fs::canonicalize(d).unwrap();
        std::os::unix::fs::symlink(d.join("r/a"), d.join("m/a")).unwrap();
        let a = pb(&d.join("r/a")).to_vec();
        assert_eq!(mods(&d.join("m"), &d.join("q")), (vec![a.clone()], vec![pb(&d.join("r/a/.pages")).to_vec()]), "a cell elsewhere");
        assert_eq!(mods(&d.join("m"), &d.join("r/in")), (vec![], vec![]), "its own repo's");
        assert_eq!(mods(&d.join("m"), &d).0, vec![a], "a folder above that is no repo");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn what_starts_by_itself_is_read_only() {
        let h = std::env::temp_dir().join(format!("kit-timed-{}", std::process::id()));
        for x in ["Library/LaunchAgents", ".config/systemd/user", "A b/app", "jobs", "logs", "w/repo", "bin"] {
            std::fs::create_dir_all(h.join(x)).unwrap();
        }
        let h = std::fs::canonicalize(h).unwrap();
        for x in ["A b/app/run.py", "jobs/a.sh", "jobs/b", "logs/x.log", "w/repo/own.sh", "top.sh", "bin/x"] {
            std::fs::write(h.join(x), "").unwrap();
        }
        let q = h.display();
        std::fs::write(h.join("Library/LaunchAgents/a.plist"), format!("<key>ProgramArguments</key><array><string>/bin/sh</string><string>{q}/A b/app/run.py</string><string>cd /; ~/jobs/a.sh &gt;&gt;{q}/logs/x.log</string></array><key>StandardOutPath</key><string>{q}/logs/x.log</string>")).unwrap();
        std::fs::write(h.join(".config/systemd/user/b.service"), "[Service]\nExecStart=/bin/bash %h/jobs/b\nExecStop=%h/top.sh\nWorkingDirectory=%h/w\nExecStartPre=%h/w/repo/own.sh\n").unwrap();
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
        std::fs::remove_dir_all(&h).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn what_git_runs_a_program_from_is_read_only() {
        let d = std::env::temp_dir().join(format!("kit-git-{}", std::process::id()));
        std::fs::create_dir_all(d.join("r/sub")).unwrap();
        std::fs::create_dir_all(d.join("no")).unwrap();
        let d = std::fs::canonicalize(d).unwrap();
        let g = |at: &str, a: &[&str]| {
            let o = Command::new("git").current_dir(d.join(at)).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(a).output().unwrap();
            assert!(o.status.success(), "{a:?}: {}", s(&o.stderr));
        };
        g("r", &["init", "-q"]);
        g("r", &["commit", "-q", "--allow-empty", "-m", "a"]);
        g("r", &["worktree", "add", "-q", "../w", "-b", "w"]);
        std::fs::write(d.join("more"), "[a]\nb = 1\n").unwrap();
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
        assert!(!has("w").iter().any(|x| x.ends_with("config.worktree")), "git does not read it here");
        g("r", &["config", "extensions.worktreeConfig", "true"]);
        assert_eq!(miss("w", &["r/.git/config.worktree", "r/.git/worktrees/w/config.worktree"]), [""; 0], "{:?}", has("w"));
        // a repo inside it: one that was there is locked and stays, one that came later is put aside
        let sh = Sh::new(d.join("conf"));
        for x in ["r/old", "r/new"] {
            std::fs::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
            g("r", &["add", &x[2..]]);
            if x == "r/old" {
                keep_inner(&sh, b"t1", b"x", &d.join("r/sub")).unwrap();
                assert!(has("r").contains(&"r/old/.git".to_string()));
            }
        }
        std::fs::create_dir_all(d.join("r/new/.git.from-gpt")).unwrap();
        // (another repo, by a link where one in the index was; and by .. in an index written by hand)
        for x in ["out", "r/lnk"] {
            std::fs::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        g("r", &["add", "lnk"]);
        std::fs::rename(d.join("r/lnk"), d.join("was-lnk")).unwrap();
        std::os::unix::fs::symlink(d.join("out"), d.join("r/lnk")).unwrap();
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap(); // (a list still there is not written over)
        let said = drop_inner(&sh, b"t1");
        assert!(said.len() == 1 && said[0].contains("r/new/.git"), "{said:?}");
        assert!(d.join("r/old/.git").exists() && !d.join("r/new/.git").exists() && d.join("r/new/.git.from-gpt-1/config").is_file());
        assert!(d.join("out/.git").is_dir(), "a link is not followed");
        assert!(drop_inner(&sh, b"t1").is_empty(), "no list kept: nothing is touched");
        std::fs::remove_file(d.join("r/lnk")).unwrap();
        g("r", &["rm", "-q", "--cached", "lnk"]);
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap();
        let h = String::from_utf8(git_in(&d.join("out"), &["rev-parse", "HEAD"]).unwrap()).unwrap();
        g("r", &["update-index", "--add", "--cacheinfo", &format!("160000,{},xx/out", h.trim())]);
        let i = d.join("r/.git/index");
        let mut b = std::fs::read(&i).unwrap();
        let at = b.windows(6).position(|w| w == b"xx/out").unwrap();
        b[at..at + 2].copy_from_slice(b"..");
        let n = b.len();
        b[n - 20..].fill(0);
        std::fs::write(&i, b).unwrap();
        assert!(matches!(inner(&d.join("r")), Some(Err(_))));
        let said = drop_inner(&sh, b"t1");
        assert!(said.len() == 2 && d.join("out/.git").is_dir() && d.join("r/.git/index.from-gpt").is_file() && matches!(inner(&d.join("r")), Some(Ok(_))), "{said:?}");
        keep_inner(&sh, b"t1", b"x", &d.join("r")).unwrap();
        std::fs::write(&i, "no index").unwrap();
        assert!(drop_inner(&sh, b"t1")[0].contains("index") && inner_file(&sh, b"t1").exists(), "said, and looked at again");
        std::fs::remove_file(&i).unwrap();
        // where its role works, not the cell's folder: one in no index too; a worktree of a repo that was there stays, one that
        // says so and has its settings elsewhere does not
        forget(&sh, b"t1");
        for x in ["src/k/crates", "src/k/old", "cell", "conf"] {
            std::fs::create_dir_all(d.join(x)).unwrap();
        }
        std::fs::write(d.join("conf/office.conf"), format!("fence.repos={0}/src\nfence.work.x={0}/src/k\n", d.display())).unwrap();
        let sh = Sh::new(d.join("conf")); // (it reads office.conf once)
        for x in ["src/k", "src/k/old"] {
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        keep_inner(&sh, b"t1", b"x", &d.join("cell")).unwrap();
        g("src/k/crates", &["init", "-q"]);
        g("src/k", &["worktree", "add", "-q", "../../cell/wt", "-b", "wt"]);
        g("src/k", &["worktree", "add", "-q", "../../cell/bad", "-b", "bad"]);
        std::fs::write(d.join("src/k/.git/worktrees/bad/commondir"), pb(&d.join("out/.git"))).unwrap();
        std::fs::create_dir_all(d.join("cell/1/2/3/4/5/6")).unwrap();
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
        std::fs::write(d.join("cell/s1/.git"), cat(&[b"gitdir: ", &pb(&wt.join("s1 ")), b"\n"])).unwrap();
        std::fs::write(wt.join("s2/commondir"), "../.. \n").unwrap();
        let deep = format!("cell/ok/{}", (1..15).map(|i| i.to_string()).collect::<Vec<_>>().join("/"));
        for x in ["cell/ok/target/x", &deep] {
            std::fs::create_dir_all(d.join(x)).unwrap();
            g(x, &["init", "-q"]);
            g(x, &["commit", "-q", "--allow-empty", "-m", "a"]);
        }
        g("src/k", &["worktree", "add", "-q", "../../cell/ok/target/w", "-b", "tw"]);
        std::fs::create_dir_all(d.join("cell/ok/target/w/Pods/y")).unwrap();
        g("cell/ok/target/w/Pods/y", &["init", "-q"]);
        g("cell/ok/target/w/Pods/y", &["commit", "-q", "--allow-empty", "-m", "a"]);
        g("cell/ok/target/w", &["add", "-f", "Pods/y"]);
        for x in ["target/x", "target/w", &deep["cell/ok/".len()..]] {
            g("cell/ok", &["add", "-f", x]);
        }
        g("cell/up", &["update-index", "--add", "--cacheinfo", &format!("160000,{},xx/out", h.trim())]);
        let i = wt.join("up/index");
        let mut b = std::fs::read(&i).unwrap();
        let at = b.windows(6).position(|w| w == b"xx/out").unwrap();
        b[at..at + 2].copy_from_slice(b"..");
        let n = b.len();
        b[n - 20..].fill(0);
        std::fs::write(&i, b).unwrap();
        let said = drop_inner(&sh, b"t1").join("\n");
        let left_: Vec<&str> = ["cell/s1/.git", "cell/s2/.git", "cell/ok/target/x/.git", &format!("{deep}/.git"), "cell/ok/target/w/Pods/y/.git"].into_iter().filter(|x| there(x)).map(|x| x.to_string().leak() as &str).collect();
        assert!(left_.is_empty(), "{left_:?}\n{said}");
        assert!(["cell/ok/.git", "cell/ok/target/w/.git", "cell/up/.git", "cell/wt/.git", "src/k/.git/worktrees/up/index.from-gpt"].iter().all(|x| there(x)), "{said}");
        // (a worktree's own submodules)
        std::fs::create_dir_all(d.join("r/.git/worktrees/w/modules/s")).unwrap();
        assert_eq!((miss("w", &["r/.git/worktrees/w/modules"]), miss("r", &["r/.git/worktrees/w/modules"])), (vec![], vec![]));
        // the repos in a cell's folder: found 4 down, not in a build's; a bare one, and a cell in it
        std::fs::create_dir_all(d.join("c/1/2/3/4/5")).unwrap();
        std::fs::create_dir_all(d.join("c/target/x")).unwrap();
        for x in ["c/1", "c/1/2/3/4", "c/1/2/3/4/5", "c/target/x"] {
            g(x, &["init", "-q"]);
        }
        g("c", &["init", "-q", "--bare", "b.git"]);
        std::os::unix::fs::symlink(d.join("r"), d.join("c/link")).unwrap();
        let mut v = Vec::new();
        assert!(repos(&d.join("c"), &mut 0, 4, &mut v));
        v.sort();
        assert_eq!(v, ["c/1", "c/1/2/3/4", "c/b.git"].map(|x| d.join(x)));
        assert_eq!(miss("c/b.git", &["c/b.git/config", "c/b.git/hooks"]), [""; 0], "{:?}", has("c/b.git"));
        // a worktree left alone: only a worktree, only an old one
        assert_eq!((left(&d.join("w")), left(&d.join("r"))), (None, None));
        for x in ["HEAD", "index", "logs/HEAD"] {
            let f = std::fs::File::options().append(true).open(d.join("r/.git/worktrees/w").join(x)).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400)).unwrap();
        }
        assert_eq!(left(&d.join("w")), Some(d.join("r/.git/worktrees/w")));
        assert_eq!((real(&d.join("c/link/x/y")), real(&d.join("c/link"))), (Some(d.join("r/x/y")), Some(d.join("r"))));
        std::fs::write(d.join("no/.git"), "gitdir: /nowhere\n").unwrap();
        assert!(git(&d.join("no")).is_err(), "a .git git cannot read");
        std::fs::remove_dir_all(&d).unwrap();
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
        for x in ["x", "~/a*/b", "~/../b", "~/a\"b", ""] {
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
