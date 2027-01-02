//! (#1532) kit pr: a cell's branch to where it goes, and its PR. One way for every cell, whichever program is in it: what it may send is
//! its role's (office.conf's send.<role>), and the login that sends is never the cell's. The cell leaves a git bundle and a request in
//! its tab's folder (BOX: fence.rs lets that cell write there, and no other); kit, outside any sandbox, reads them, asks the table, and pushes that very commit from a repo of its own.
//!   send.repo.<name>=pr|push <git address> <main branch>      send.<role>=<name> <branch, or a beginning ending in />, …
//!   (a push repo's may be a whole ref: refs/scratch/…)
//! Never: a branch that would lose commits (no force), a PR's repo's main. A push repo's main only what a card says passed review.
use crate::hooks::kit_cmd;
use crate::sh::{p, s, Sh, B};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BOX: &str = "cache/pr";
const TEXT: u64 = 64 * 1024;
const PACK: u64 = 100 * 1024 * 1024;

struct Repo {
    name: String,
    pr: bool,
    url: String,
    main: String,
}
struct Ask {
    repo: String,
    branch: String,
    sha: String,
    role: String,
    task: String,
    title: String,
    /// a PR asked for before, with no answer, is not there: the cell looked
    again: bool,
    body: String,
}

fn repo(sh: &Sh, name: &str) -> Option<Repo> {
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return None;
    }
    let l = s(&sh.office_get(&format!("send.repo.{name}")));
    let [how @ ("pr" | "push"), url, main] = l.split_whitespace().collect::<Vec<_>>()[..] else { return None };
    Some(Repo { name: name.into(), pr: how == "pr", url: url.into(), main: main.into() })
}
/// each repo office.conf says where it is: (name, address, main branch)
pub(crate) fn repos(sh: &Sh) -> Vec<(String, String, String)> {
    let c = crate::nf::read(sh.conf.join("office.conf")).unwrap_or_default();
    let names = crate::sh::lines(&c).filter_map(|l| s(l).trim().strip_prefix("send.repo.")?.split_once('=').map(|x| x.0.trim().to_string())).collect::<Vec<_>>();
    names.iter().filter_map(|n| repo(sh, n)).map(|r| (r.name, r.url, r.main)).collect()
}
/// what ROLE may send: (repo, branch or its beginning)
fn rights(sh: &Sh, role: &str) -> Vec<(String, String)> {
    if role.is_empty() || !role.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return Vec::new();
    }
    crate::fence::list(sh, &format!("send.{role}")).iter().filter_map(|x| s(x).split_once(' ').map(|(a, b)| (a.to_string(), b.trim().to_string()))).collect()
}
fn words(v: &[(String, String)]) -> String {
    v.iter().map(|(r, b)| format!("{r} {b}{}", if b.ends_with('/') { "…" } else { "" })).collect::<Vec<_>>().join("、")
}
/// for a handover: what that role sends with kit pr, or nothing
pub(crate) fn told(sh: &Sh, role: &str) -> Option<String> {
    Some(rights(sh, role)).filter(|v| !v.is_empty()).map(|v| words(&v))
}
fn plain(b: &str) -> bool {
    !b.is_empty() && b.len() <= 120 && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c)) && !b.contains("..") && b.split('/').all(|x| !x.is_empty() && !x.starts_with(['.', '-']) && !x.ends_with('.') && !x.ends_with(".lock"))
}
fn sha(x: &str) -> bool {
    x.len() == 40 && x.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}
/// ROLE may send A: where to. The one place that decides, for the command and for kit's own sending
fn may(sh: &Sh, role: &str, a: &Ask) -> Result<Repo, String> {
    let v = rights(sh, role);
    if v.is_empty() {
        return Err(format!("{} 還沒有設定能送哪些 repo（office.conf 的 send.{role}）", if role.is_empty() { "沒有角色的格" } else { role }));
    }
    if !plain(&a.branch) || !sha(&a.sha) {
        return Err("分支名或 commit 寫得不對（commit 要完整 40 碼）".into());
    }
    if !v.iter().any(|(r, b)| *r == a.repo && if b.ends_with('/') { a.branch.starts_with(b.as_str()) } else { a.branch == *b }) {
        return Err(format!("{role} 能送的是：{}。{} 的 {} 不在裡面", words(&v), a.repo, a.branch));
    }
    let r = repo(sh, &a.repo).ok_or_else(|| format!("office.conf 沒有寫 {} 在哪裡（send.repo.{}）", a.repo, a.repo))?;
    // (a push repo may take refs/scratch/…; no second way to write a branch's name, its main's least of all)
    if a.branch.starts_with("refs/heads/") || r.pr && a.branch.starts_with("refs/") {
        return Err("分支寫名字就好，不要寫 refs/heads/；開 PR 的 repo 只收一般的分支".into());
    }
    if r.pr && a.branch == r.main {
        return Err(format!("{} 的主線只能經 PR 進去", a.repo));
    }
    if r.pr && a.title.trim().is_empty() {
        return Err("開 PR 要有標題".into());
    }
    Ok(r)
}

// ---------- the cell's half ----------
/// kit pr --to REPO --branch NAME [--task N] [--title T] [--body-file F] [--base REF], in the repo whose HEAD is sent
pub fn main(raw: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf);
    let say = |m: String| {
        crate::sh::put(true, format!("kit: {m}\n").as_bytes());
        1
    };
    let (mut a, mut body, mut base) = (Ask { repo: String::new(), branch: String::new(), sha: String::new(), role: String::new(), task: String::new(), title: String::new(), again: false, body: String::new() }, None, None);
    let mut i = raw.iter();
    while let Some(k) = i.next() {
        if k == b"--again" {
            a.again = true;
            continue;
        }
        let Some(v) = i.next().map(|v| s(v)) else { return say(USAGE.into()) };
        match k.as_slice() {
            b"--to" => a.repo = v,
            b"--branch" => a.branch = v,
            b"--task" => a.task = v.trim_start_matches('#').into(),
            b"--title" => a.title = v.replace(['\n', '\r'], " "),
            b"--body-file" => body = Some(v),
            b"--base" => base = Some(v),
            _ => return say(USAGE.into()),
        }
    }
    let id = sh.addr_here(&sh.here_tab().0);
    if id.is_empty() || id.contains(&b'/') {
        return say("要從格子裡跑".into());
    }
    let role = match of(&sh, &id) {
        Ok(r) => r,
        Err(e) => return say(e),
    };
    a.role = role.clone();
    if a.repo.is_empty() || a.branch.is_empty() {
        let v = rights(&sh, &role);
        return say(format!("{USAGE}\n這格（{role}）能送：{}", if v.is_empty() { "還沒有設定".into() } else { words(&v) }));
    }
    let git = |x: &[&str]| Command::new("git").args(x).stdin(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| s(o.stdout.trim_ascii()));
    let Some(h) = git(&["rev-parse", "--verify", "HEAD^{commit}"]) else { return say("這裡不是 git repo，或還沒有 commit".into()) };
    a.sha = h;
    if let Some(f) = body {
        match crate::nf::read_to_string(&f) {
            Ok(t) => a.body = t,
            Err(e) => return say(format!("讀不到 {f}：{e}")),
        }
    }
    let r = match may(&sh, &role, &a) {
        Ok(r) => r,
        Err(e) => return say(e),
    };
    let Some(base) = base.map(Some).unwrap_or_else(|| [format!("origin/{}", r.main), format!("ci/{}", r.main), r.main.clone()].into_iter().find(|x| git(&["rev-parse", "-q", "--verify", &format!("{x}^{{commit}}")]).is_some())) else {
        return say(format!("找不到主線 {}：用 --base <已經在主線上的 commit> 指出來", r.main));
    };
    let to = sh.tab_dir(&id).join(BOX);
    if let Err(e) = crate::nf::create_dir_all(&to) {
        return say(format!("{}：{e}", to.display()));
    }
    // (a cell in no sandbox writes where one in a sandbox may have left a link)
    let Some(to) = at(&sh, &id) else { return say(format!("{} 是連結：拿掉再跑一次", to.display())) };
    let name = format!("{}-{}", a.branch.replace(|c: char| !c.is_ascii_alphanumeric(), "-").to_ascii_lowercase(), &a.sha[..8]);
    // (the request last: what is read by is there then)
    let (pack, req) = (to.join(format!("{name}.bundle")), to.join(format!("{name}.txt")));
    let _ = (crate::nf::remove_file(&pack), crate::nf::remove_file(&req));
    if git(&["bundle", "create", &pack.to_string_lossy(), "HEAD", &format!("^{base}")]).is_none() {
        return say(format!("打包不了 {base}..HEAD：跟主線一樣就沒有東西可以送；不然看 git bundle create 說什麼"));
    }
    let t = format!("repo: {}\nbranch: {}\nsha: {}\nrole: {}\ntask: {}\ntitle: {}\nagain: {}\n\n{}", a.repo, a.branch, a.sha, a.role, a.task, a.title, a.again, a.body);
    // (put there whole: the patrol reads a request as soon as it has its name)
    let new = to.join(format!("{name}.new"));
    let _ = crate::nf::remove_file(&new);
    if let Err(e) = crate::nf::write(&new, t).and_then(|()| crate::nf::rename(&new, &req)) {
        return say(format!("寫不進 {}：{e}", to.display()));
    }
    crate::sh::put(false, format!("交給 kit 了：{} 的 {}，{}。幾分鐘內由這台的 kit {}，結果會送回 {}（事件 on:{}）。沒送成會說原因，照著改好再跑一次。\n", a.repo, a.branch, &a.sha[..8], if r.pr { "推上去、開 PR" } else { "推上去" }, s(&id), key(&id, &name)).as_bytes());
    0
}
const USAGE: &str = "用法：在要送的 repo 裡 kit pr --to <repo> --branch <分支> [--task 卡號] [--title 標題] [--body-file 檔] [--base 主線的 commit] [--again]";
/// the event of what came of NAME from cell ID: 40 letters at most (task_w.rs's on:), a longer one cut, what it was in the last eight
fn key(id: &[u8], name: &str) -> String {
    let k = format!("pr-{}-{name}", s(id));
    if k.len() <= 40 {
        return k;
    }
    let h: String = crate::sha::sha256(k.as_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{h}", &k[..31])
}
/// cell ID's role, as kit has it where the cell cannot write
fn of(sh: &Sh, id: &[u8]) -> Result<String, String> {
    crate::swap::role_now(sh, id).map(|r| s(&r)).map_err(|e| format!("認不出這格的角色：{e}"))
}

// ---------- kit's half ----------
fn home(sh: &Sh) -> PathBuf {
    sh.conf.join("ctx/pr")
}
/// where cell ID leaves them: its own folder, no link elsewhere
fn at(sh: &Sh, id: &[u8]) -> Option<PathBuf> {
    let t = std::fs::canonicalize(sh.tab_dir(id)).ok()?.join(BOX);
    std::fs::canonicalize(&t).ok().filter(|x| *x == t)
}
/// what is at NAME in FROM, at most MOST, and its stamp: a plain file with that one name, there itself
fn bytes(from: &Path, name: &str, most: u64) -> Result<(B, String), String> {
    use std::io::Read;
    let h = crate::nf::open_now(&from.join(name)).map_err(|e| format!("打不開 {name}：{e}"))?;
    let m = h.metadata().map_err(|e| format!("讀不到 {name}：{e}"))?;
    if !m.is_file() || crate::fence::twice(&h) || crate::nf::real(&h).is_none_or(|x| x != from.join(name)) {
        return Err(format!("{name} 不是一般的檔案，或是連結"));
    }
    let mut b = B::new();
    if h.take(most + 1).read_to_end(&mut b).is_err() || b.len() as u64 > most {
        return Err(format!("{name} 讀不到，或超過 {} MB", (most >> 20).max(1)));
    }
    Ok((b, stamp(&m)))
}
/// what tells a request from a later one of its name
fn stamp(m: &std::fs::Metadata) -> String {
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
    format!("{t} {}", m.len())
}
fn read(t: &[u8]) -> Result<Ask, String> {
    let t = std::str::from_utf8(t).map_err(|_| "送件單不是 UTF-8 的文字")?;
    let (h, body) = t.split_once("\n\n").unwrap_or((t, ""));
    let g = |k: &str| h.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().chars().filter(|c| !c.is_control()).collect::<String>()).unwrap_or_default();
    Ok(Ask { repo: g("repo:"), branch: g("branch:"), sha: g("sha:"), role: g("role:"), task: g("task:"), title: g("title:").chars().take(200).collect(), again: g("again:") == "true", body: body.into() })
}
/// the requests of cell ID not looked at yet as they are now: (name, what tells this one from a later one)
fn waiting(sh: &Sh, id: &[u8]) -> Vec<(String, String)> {
    let Some(from) = at(sh, id) else { return Vec::new() };
    let ok = |n: &str| n.len() <= 200 && n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    let mut v: Vec<(String, String)> = crate::nf::read_dir(&from).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().into_string().ok()?.strip_suffix(".txt").filter(|n| ok(n))?.to_string();
        let w = stamp(&e.path().symlink_metadata().ok()?);
        (crate::nf::read_to_string(home(sh).join(p(id)).join(&n)).ok().as_deref() != Some(&w)).then_some((n, w))
    }).collect();
    v.sort();
    v.truncate(20);
    v
}
/// the patrol's: what the cells TABS left is sent by a kit of its own (a fetch may take minutes), one at a time
pub(crate) fn patrol(sh: &Sh, tabs: &[B]) {
    let go: Vec<&B> = tabs.iter().filter(|a| !waiting(sh, a).is_empty()).collect();
    if go.is_empty() || lock(sh).is_none() {
        return;
    }
    let mut c = crate::hooks::kit_self();
    c.args(["office", "pr-run"]).args(go.iter().map(|a| p(a))).env_remove("HC_SCOPE").env_remove("HC_TERMINAL_ID").env_remove("KIT_TAB");
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if std::env::var_os("KIT_RELAUNCH_WAIT").is_some_and(|v| v == "1") {
        let _ = c.status();
        return;
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let _ = c.spawn();
}
/// the one that sends on this machine: held as long as what comes back is, by the system (none is left by one that died)
fn lock(sh: &Sh) -> Option<std::fs::File> {
    crate::nf::create_dir_all(home(sh)).ok()?;
    let f = crate::nf::OpenOptions::new().create(true).append(true).open(home(sh).join(".lock")).ok()?;
    f.try_lock().ok().map(|()| f)
}
/// kit office pr-run TAB… (the patrol's)
pub fn run_main(a: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf);
    if !sh.here_tab().0.is_empty() {
        crate::sh::put(true, "kit: office pr-run 只由這台的 kit office patrol 叫\n".as_bytes());
        return 1;
    }
    let Some(_one) = lock(&sh) else { return 0 };
    for id in a {
        for (n, w) in waiting(&sh, id) {
            // (looked at from here on, whatever comes of it: one that ends kit is not tried for ever. By the stamp of what was read:
            // one put there since is another)
            let it = at(&sh, id).ok_or_else(|| "送件的資料夾不在了，或是連結".to_string()).and_then(|from| bytes(&from, &format!("{n}.txt"), TEXT));
            let w = it.as_ref().map_or(w, |x| x.1.clone());
            let d = home(&sh).join(p(id));
            if crate::nf::create_dir_all(&d).is_err() || !crate::provider::write_record(&d, &n, w.as_bytes()) {
                continue;
            }
            let (ask, r) = one(&sh, id, &n, it.map(|x| x.0));
            let m = match &r {
                Ok(m) => m.clone(),
                Err(e) => format!("沒送成：{e}"),
            };
            crate::swap::log(&sh, id, &format!("kit pr {n}：{m}"));
            let (k, note) = (key(id, &n), m.chars().take(400).collect::<String>());
            let task = ask.as_ref().map(|a| a.task.as_bytes()).filter(|t| !t.is_empty() && t.iter().all(u8::is_ascii_digit));
            // (the cell is told itself: an event goes to who waits for it, and no one may)
            let to = format!("{}kit pr {n}：{note}", task.map_or(String::new(), |t| format!("[#{}] ", s(t))));
            let told = sh.tell_send(id, to.as_bytes(), Some(k.as_bytes()), None);
            let mut v: Vec<&[u8]> = vec![b"event", b"on", k.as_bytes(), if r.is_ok() { b"done" } else { b"fail" }, b"--note", note.as_bytes()];
            if let Some(t) = task {
                v.extend([&b"--task"[..], t]);
            }
            let kept = kit_cmd(&v).status().is_ok_and(|x| x.success());
            if !told || !kept {
                crate::swap::log(&sh, id, &format!("kit pr {n}：結果{}{}", if told { "" } else { "沒送到這格 " }, if kept { "" } else { "沒記成事件" }));
            }
        }
    }
    0
}
/// as whom, where to and by which login: what must be the same from the start to the last thing sent
struct Right {
    role: String,
    repo: Repo,
    ssh: String,
}
/// what cell ID may send, asked of the files as they are now
fn right(sh: &Sh, id: &[u8], a: &Ask) -> Result<Right, String> {
    let sh = Sh::new(sh.conf.clone());
    let role = of(&sh, id)?;
    if role != a.role {
        return Err(format!("這格現在是 {role}，送件時是 {}：再跑一次 kit pr", a.role));
    }
    may(&sh, &role, a).map(|repo| Right { role, repo, ssh: s(&sh.office_get("send.ssh")) })
}
fn one(sh: &Sh, id: &[u8], name: &str, it: Result<B, String>) -> (Option<Ask>, Result<String, String>) {
    let a = match it.and_then(|t| read(&t)) {
        Ok(a) => a,
        Err(e) => return (None, Err(e)),
    };
    let r = right(sh, id, &a).and_then(|r| {
        let f = home(sh).join(".in.bundle");
        let b = at(sh, id).ok_or_else(|| "送件的資料夾不在了，或是連結".to_string()).and_then(|from| bytes(&from, &format!("{name}.bundle"), PACK))?.0;
        // (git takes a file that is no bundle for a word of where a repo is, gitdir: …: one the cell cannot read would be sent)
        if ![&b"# v2 git bundle\n"[..], b"# v3 git bundle\n"].iter().any(|h| b.starts_with(h)) {
            return Err(format!("{name}.bundle 不是 git bundle"));
        }
        crate::nf::write(&f, b).map_err(|e| e.to_string())?;
        let o = send(sh, id, &a, &r, &f);
        let _ = crate::nf::remove_file(&f);
        o
    });
    (Some(a), r)
}
/// A, in the bundle F, to R and its PR
fn send(sh: &Sh, id: &[u8], a: &Ask, as_: &Right, f: &Path) -> Result<String, String> {
    let (r, ssh) = (&as_.repo, &as_.ssh);
    let d = home(sh).join(".repo").join(&r.name);
    let same = || {
        let n = right(sh, id, a)?;
        let it = |x: &Right| (x.repo.pr, x.repo.url.clone(), x.repo.main.clone(), x.ssh.clone());
        if it(&n) == it(as_) { Ok(()) } else { Err(format!("office.conf 的 {} 或 send.ssh 剛改過：再送一次", r.name)) }
    };
    let git = |x: &[&str]| -> Result<String, String> {
        let mut c = Command::new("git");
        for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("GIT_")) {
            c.env_remove(k);
        }
        if !ssh.is_empty() {
            c.env("GIT_SSH_COMMAND", format!("ssh -F '{}'", s(&crate::run::home()).to_string() + "/" + ssh.trim_start_matches("~/")));
        }
        c.env("GIT_TERMINAL_PROMPT", "0").args(["-c", "core.hooksPath=/dev/null", "-c", "transfer.fsckObjects=true", "-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=60", "-C"]).arg(&d).args(x);
        let o = c.stdin(Stdio::null()).output().map_err(|e| format!("git：{e}"))?;
        if o.status.success() { Ok(s(o.stdout.trim_ascii())) } else { Err(why(&o.stderr)) }
    };
    crate::nf::create_dir_all(&d).map_err(|e| e.to_string())?;
    if !d.join("HEAD").exists() {
        git(&["init", "-q", "--bare"])?;
    }
    let to = if a.branch.starts_with("refs/") { a.branch.clone() } else { format!("refs/heads/{}", a.branch) };
    let there = || git(&["ls-remote", &r.url, &to]).map(|o| o.split_whitespace().next().unwrap_or("").to_string());
    git(&["fetch", "-q", "--no-tags", &r.url, &format!("+refs/heads/{}:refs/kit/main", r.main)]).map_err(|e| format!("拿不到 {} 的主線：{e}", r.name))?;
    let was = there().map_err(|e| format!("問不到 {}：{e}", r.name))?;
    if !was.is_empty() {
        git(&["fetch", "-q", "--no-tags", &r.url, &format!("+{to}:refs/kit/was")]).map_err(|e| format!("拿不到原本的分支：{e}"))?;
    }
    let file = f.to_string_lossy();
    // (a bundle and whole, on commits that are here, of that one commit alone)
    git(&["bundle", "verify", "-q", &file]).map_err(|_| "送來的包壞了，或它接的那版主線上沒有".to_string())?;
    if git(&["bundle", "list-heads", &file])? != format!("{} HEAD", a.sha) {
        return Err("包裡的 commit 跟送件單寫的不一樣".into());
    }
    git(&["fetch", "-q", "--no-tags", &file, "+HEAD:refs/kit/in"]).map_err(|e| format!("送來的包讀不進來：{e}"))?;
    if git(&["rev-parse", "refs/kit/in^{commit}"])? != a.sha {
        return Err("包裡的 commit 跟送件單寫的不一樣".into());
    }
    let on = |x: &str| git(&["merge-base", "--is-ancestor", x, "refs/kit/in"]).is_ok();
    if git(&["merge-base", "refs/kit/main", "refs/kit/in"]).is_err() {
        return Err("跟主線沒有共同的起點".into());
    }
    // (host/owner/repo)
    let at = r.url.trim_end_matches(".git").trim_start_matches("https://").to_string();
    let gh = |x: &[&str]| -> Result<String, String> {
        let o = Command::new("gh").args(x).args(["--repo", &at]).current_dir(home(sh)).env("GH_PROMPT_DISABLED", "1").stdin(Stdio::null()).output().map_err(|e| format!("gh：{e}"))?;
        if o.status.success() { Ok(s(o.stdout.trim_ascii())) } else { Err(why(&o.stderr)) }
    };
    // the PRs of that branch, of this repo's own, closed ones too: (how it is, the commit it is at, its address)
    let prs = || -> Result<Vec<(String, String, String)>, String> {
        let o = gh(&["pr", "list", "--head", &a.branch, "--base", &r.main, "--state", "all", "--limit", "100", "--json", "state,url,headRefOid,isCrossRepository", "--jq", ".[] | select(.isCrossRepository | not) | .state + \" \" + .headRefOid + \" \" + .url"])?;
        let one = |l: &str| match l.split(' ').collect::<Vec<_>>()[..] {
            [how @ ("OPEN" | "CLOSED" | "MERGED"), h, u] if sha(h) && u.starts_with("https://") => Ok((how.into(), h.into(), u.into())),
            _ => Err("gh 回的看不懂".to_string()),
        };
        o.lines().map(one).collect()
    };
    // the open one, and at that very commit (the other side takes a moment). None: that commit never had one, and there was none open
    // when this began (WAS) or at a look since: one closed or gone in between is not opened again
    let open = |mut was: bool| -> Result<Option<String>, String> {
        for wait in [1, 2, 4, 0] {
            let all = prs()?;
            if let Some(Some(m)) = over(&all, &a.sha) {
                return Err(m);
            }
            match all.into_iter().filter(|x| x.0 == "OPEN").collect::<Vec<_>>()[..] {
                [] if was => return Err("剛才還開著的那個現在不在了".into()),
                [] => return Ok(None),
                [(_, ref h, ref u)] if *h == a.sha => return Ok(Some(u.clone())),
                [_, _, ..] => return Err("同一個分支有兩個以上開著的 PR".into()),
                _ => was = true,
            }
            std::thread::sleep(std::time::Duration::from_secs(wait));
        }
        Err("開著的那個 PR 不在這個 commit".into())
    };
    // a PR asked for before, with no answer: time does not say it was not opened. Nothing else is sent to that branch until that very
    // one is seen, at the commit it was asked for, or the cell that asked looked and says so of the same commit (--again)
    let (asked, mark) = (home(sh).join("asked"), format!("{}-{}", r.name, a.branch.replace('/', "..")));
    let noted = asked.join(&mark);
    let clear = || crate::nf::remove_file(&noted).map_err(|e| format!("清不掉上次開 PR 的紀錄：{e}"));
    let mut was_open = false;
    if r.pr {
        let all = prs().map_err(|e| format!("問不到這個分支有哪些 PR：{e}。什麼都沒送"))?;
        was_open = all.iter().any(|x| x.0 == "OPEN");
        if !matches!(noted.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
            let t = crate::nf::read_to_string(&noted).unwrap_or_default();
            let [_, url, branch, main, old, who, role] = t.trim_end_matches('\n').split('\t').collect::<Vec<_>>()[..] else {
                return Err(format!("上次開這個 PR 的紀錄讀不懂，什麼都沒送：{}", noted.display()));
            };
            if (url, branch, main) != (at.as_str(), a.branch.as_str(), r.main.as_str()) || !sha(old) {
                return Err(format!("上次開這個 PR 的紀錄對不上現在的 repo、分支或主線，什麼都沒送：{}", noted.display()));
            }
            let seen = over(&all, old);
            if seen.is_none() && !(a.again && (who, role, old) == (s(id).as_str(), as_.role.as_str(), a.sha.as_str())) {
                return Err(format!("上次由 {who}（{role}）在 {} 開這個 PR 沒等到回答，現在查不到那一個，所以什麼都沒送、也沒有再開。上網看過確定沒有，由 {who} 在同一個 commit 用同一個指令加 --again 再跑一次", &old[..8]));
            }
            clear()?;
            if let Some(Some(m)) = seen {
                return Err(format!("上次那個 {m}。這次什麼都沒送；後面還有新的 commit 要送，就再跑一次"));
            }
        }
        if let Some(Some(m)) = over(&all, &a.sha) {
            return Err(format!("這個 commit 的 {m}，沒有再開"));
        }
    }
    if was != a.sha {
        if !was.is_empty() && !on("refs/kit/was") {
            return Err(format!("{} 上已經有別的 commit（{}），推了會蓋掉：先接上去，或換一個分支名", a.branch, &was[..was.len().min(8)]));
        }
        if git(&["rev-list", "--count", "refs/kit/main..refs/kit/in"])? == "0" {
            return Err("跟主線一樣，沒有東西可以送".into());
        }
        if a.branch == r.main {
            passed(a)?;
        }
        same()?;
        let e = git(&["push", "-q", &r.url, &format!("{}:{to}", a.sha)]).err();
        // (asked of the other side, whatever push said)
        if there().ok().as_deref() != Some(&a.sha) {
            return Err(format!("沒推上去：{}", e.unwrap_or_else(|| "那邊的分支不是這個 commit".into())));
        }
    }
    if !r.pr {
        return Ok(format!("推上 {} 的 {} 了（{}）", r.name, a.branch, &a.sha[..8]));
    }
    if let Some(u) = open(was_open).map_err(|e| format!("分支推上去了，PR 的狀況不明（沒有開新的）：{e}"))? {
        return Ok(format!("分支在 {}，PR 是原本那個：{u}", &a.sha[..8]));
    }
    if there().ok().as_deref() != Some(&a.sha) {
        return Err("分支推上去了，又被別人動過，PR 沒開".into());
    }
    let b = home(sh).join(".body");
    let by = format!("{}/{}（{}）", s(&sh.office_get("machine")), s(id), as_.role);
    crate::nf::write(&b, format!("{}\n\n由 {by} 用 kit pr 送出{}\n", a.body.trim_end(), if a.task.is_empty() { String::new() } else { format!("，任務 #{}", a.task) })).map_err(|e| e.to_string())?;
    if crate::nf::create_dir_all(&asked).is_err() || !crate::provider::write_record(&asked, &mark, format!("{}\t{at}\t{}\t{}\t{}\t{}\t{}\n", sh.now(), a.branch, r.main, a.sha, s(id), as_.role).as_bytes()) {
        return Err("分支推上去了，PR 沒開：記不下要開的紀錄".into());
    }
    // (the last thing before it)
    if let Err(e) = same() {
        clear()?;
        return Err(format!("分支推上去了，PR 沒開：{e}"));
    }
    let e = gh(&["pr", "create", "--head", &a.branch, "--base", &r.main, "--title", a.title.trim(), "--body-file", &b.to_string_lossy()]).err();
    let _ = crate::nf::remove_file(&b);
    // (asked of what is there, whatever it said)
    match open(false) {
        Ok(Some(u)) => {
            clear()?;
            Ok(format!("PR 開好了：{u}（{}，{}）", a.branch, &a.sha[..8]))
        }
        x => Err(format!("分支推上去了，PR 沒看到開成（{}）。再跑一次同一個 kit pr 只會去查；上網看過確定沒有，這格在同一個 commit 加 --again 才會再開", e.or(x.err()).unwrap_or_else(|| "查不到".into()))),
    }
}
/// of the PRs ALL (how each is, its commit, its address) the one at commit H, if there is one; and what was decided there, if it is not open
fn over(all: &[(String, String, String)], h: &str) -> Option<Option<String>> {
    let v: Vec<_> = all.iter().filter(|x| x.1 == h).collect();
    v.first().map(|x| (!v.iter().any(|x| x.0 == "OPEN")).then(|| format!("PR 已經{}：{}", if x.0 == "MERGED" { "合併" } else { "關掉" }, x.2)))
}
/// the card A names says that very commit passed review, and not taken back since
fn passed(a: &Ask) -> Result<(), String> {
    let no = || format!("推主線要先審過：--task 寫那張卡，卡上要有審查的格對 {} 的 --pass", &a.sha[..8]);
    if a.task.is_empty() || !a.task.bytes().all(|c| c.is_ascii_digit()) {
        return Err(no());
    }
    let o = kit_cmd(&[b"task", b"show", a.task.as_bytes(), b"--json"]).stdout(Stdio::piped()).output().map_err(|e| e.to_string())?;
    // (a text's own quotes are escaped there: this is the card's field)
    if o.status.success() && s(&o.stdout).contains(&format!("\"reviewed\": \"{}\"", a.sha)) { Ok(()) } else { Err(no()) }
}
/// what went wrong, in kit's own words: E, what git or gh said, may have an address or more in it, and is told and kept nowhere
fn why(e: &[u8]) -> String {
    let t = s(e).to_lowercase();
    let has = |v: &[&str]| v.iter().any(|x| t.contains(x));
    if has(&["permission denied", "authentication", "could not read username", "not logged", "http 401", "http 403", "error: 403"]) {
        "登入被拒"
    } else if has(&["could not resolve", "timed out", "unable to access", "connection", "couldn't connect"]) {
        "連不上"
    } else if has(&["rejected", "hook declined", "protected branch"]) {
        "那邊不收（分支剛被別人動過，或那邊的規則擋下）"
    } else if has(&["not found", "does not appear to be a git repository", "does not exist"]) {
        "那邊沒有這個 repo 或分支"
    } else {
        "沒見過的錯"
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branch_names() {
        for x in ["nook/a-1", "master", "refs-x", "a/b.c_d"] {
            assert!(plain(x), "{x}");
        }
        for x in ["", "-f", "a/-b", "a//b", "/a", "a/", "a/../b", "a b", "a:b", "+a", "a.lock", "a/.b", "a~1", "@{u}"] {
            assert!(!plain(x), "{x}");
        }
    }
    #[test]
    fn what_was_asked() {
        let a = read("repo: q\nbranch: nook/a\nsha: 1\nrole: r\ntask: 7\ntitle: 修\u{1b} 好\n\nbody\nrepo: other\n".as_bytes()).unwrap();
        assert_eq!((a.repo.as_str(), a.branch.as_str(), a.task.as_str(), a.title.as_str(), a.body.as_str()), ("q", "nook/a", "7", "修 好", "body\nrepo: other\n"));
    }
}
