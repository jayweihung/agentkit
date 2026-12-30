//! What a Rust section runs in (tests/lib.sh and tests/lib.ps1's part): its own throwaway folder and home, the fixture
//! sources and the user's own files, the checks, kit-rs run as ~/.local/bin/kit runs it (Windows: with kit.cmd's environment).
//! The runner's own environment and folder are never changed (the sections run in threads of one process): each program a
//! section starts gets the section's environment table and folder.
#![allow(dead_code)] // (helpers for the sections: not every one used by those written so far)
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A program's run: its exit code (-1: killed by a signal) and its stdout and stderr as one (2>&1, in the order written)
pub struct Out {
    pub rc: i32,
    text: String,
}

impl Out {
    /// stdout and stderr together, CR LF as LF, the new lines at the end gone (PowerShell's -join "`n" of the lines)
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn lines(&self) -> std::str::Lines<'_> {
        self.text.lines()
    }
    pub fn has(&self, s: &str) -> bool {
        self.text.contains(s)
    }
    /// its text with every line that is LINE taken out
    pub fn without(mut self, line: &str) -> Out {
        self.text = self.text.lines().filter(|l| *l != line).collect::<Vec<_>>().join("\n");
        self
    }
    /// the JSON value at PATH of its text (json(): kit_out's stdout is all JSON)
    pub fn json(&self, path: &str) -> String {
        json(&self.text, path)
    }
}

/// the value at PATH in the JSON TEXT, as lib.sh's jget (json.awk's get, kit_rs::json, no process started): keys joined by
/// "." (a key twice: the first); a part that is a number, where the value is an array: that element (tasks.0.id; an object:
/// the key, as before); a string with its quotes taken off, an object or array as its JSON text; "" when TEXT is not JSON or
/// nothing is there
pub fn json(text: &str, path: &str) -> String {
    let v = json_at(text, path).unwrap_or_default();
    match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(x) if !x.contains('\\') => x.to_string(), // (an escaped string: kept as JSON, \" and all)
        _ => v,
    }
}
/// the keys of the object at PATH in the JSON TEXT ("": the top), in their order; none when not an object
pub fn json_keys(text: &str, path: &str) -> Vec<String> {
    let v = json_at(text, path).and_then(|v| kit_rs::json::Doc::parse(v.as_bytes()).ok()?.keys(b"", b"")).unwrap_or_default();
    String::from_utf8_lossy(&v).lines().map(String::from).collect()
}
/// how many elements the array at PATH in the JSON TEXT has (0: none, or not an array)
pub fn json_len(text: &str, path: &str) -> usize {
    json_at(text, path).and_then(|v| items(&v).map(|i| i.len())).unwrap_or(0)
}
/// the JSON text at PATH ("": all of it)
fn json_at(text: &str, path: &str) -> Option<String> {
    kit_rs::json::Doc::parse(text.as_bytes()).ok()?;
    let mut v = text.trim().to_string();
    for k in path.split('.').filter(|_| !path.is_empty()) {
        v = match k.parse::<usize>() {
            Ok(i) if v.starts_with('[') => items(&v)?.get(i)?.to_string(),
            _ => {
                let g = kit_rs::json::Doc::parse(v.as_bytes()).ok()?.get(k.as_bytes(), b"")?;
                String::from_utf8_lossy(&g).trim_end().to_string()
            }
        };
    }
    Some(v)
}
/// the elements of the JSON array V, each its text; None: not an array
fn items(v: &str) -> Option<Vec<&str>> {
    let b = v.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (mut r, mut depth, mut st, mut q, mut esc) = (Vec::new(), 0i32, 0usize, false, false);
    for (i, c) in b.char_indices() {
        match c {
            _ if esc => esc = false,
            '\\' if q => esc = true,
            '"' => q = !q,
            '[' | '{' if !q => depth += 1,
            ']' | '}' if !q => depth -= 1,
            ',' if !q && depth == 0 => {
                r.push(b[st..i].trim());
                st = i + 1;
            }
            _ => {}
        }
    }
    if !b[st..].trim().is_empty() || !r.is_empty() {
        r.push(b[st..].trim());
    }
    Some(r)
}

/// A program's run with stdout and stderr apart (as written: CR LF kept)
pub struct Out2 {
    pub rc: i32,
    pub out: String,
    pub err: String,
}

/// A value a failed check prints
pub trait Val {
    fn val(&self) -> String;
}
impl Val for Out {
    fn val(&self) -> String {
        format!("(exit {}) {}", self.rc, self.text)
    }
}
impl Val for Out2 {
    fn val(&self) -> String {
        format!("(exit {}) stdout: {} stderr: {}", self.rc, self.out, self.err)
    }
}
impl Val for String {
    fn val(&self) -> String {
        self.clone()
    }
}
impl Val for &str {
    fn val(&self) -> String {
        self.to_string()
    }
}
impl Val for PathBuf {
    fn val(&self) -> String {
        self.display().to_string()
    }
}
impl Val for bool {
    fn val(&self) -> String {
        self.to_string()
    }
}
impl Val for i32 {
    fn val(&self) -> String {
        self.to_string()
    }
}
impl Val for usize {
    fn val(&self) -> String {
        self.to_string()
    }
}

/// what of the runner's environment a section's programs get (the rest: the section's own)
const KEEP_ENV: &[&str] = &[
    "PATH", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "TMPDIR", "USER", "LOGNAME", "SHELL", "TERM",
    // Windows: what cmd.exe, git and PowerShell need
    "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "TEMP", "TMP", "USERNAME", "USERDOMAIN", "COMPUTERNAME",
    "PROCESSOR_ARCHITECTURE", "NUMBER_OF_PROCESSORS", "OS", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData",
    "CommonProgramFiles", "PSModulePath",
];

pub struct Ctx {
    name: String,
    repo: PathBuf,
    kit_rs: PathBuf,
    dir: PathBuf,
    home: PathBuf,
    cwd: PathBuf,
    env: BTreeMap<OsString, OsString>,
    steps: bool,
    gold: RefCell<Option<BTreeMap<String, String>>>,
    gold_new: RefCell<BTreeMap<String, String>>,
    pass: Cell<u32>,
    fail: Cell<u32>,
    out: RefCell<String>,
    keep: Cell<bool>,
    path0: OsString,
}

static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl Ctx {
    /// section NAME's: a new folder under the temp folder (links resolved, as kit names source folders: macOS' /var is
    /// /private/var), its home with the user's own files, the fixture sources; PATH: bin() first (a section's own programs),
    /// then fakes/ (the runner's exe as hc that knows of no terminal; unix: as codex and claude where there are real ones,
    /// lib.sh's; Windows: the folders with a real codex or omp left out, lib.ps1's), then the runner's PATH
    pub fn new(name: &str, repo: &Path, kit_rs: &Path, steps: bool) -> std::io::Result<Ctx> {
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("kit-e2e.{name}.{}.{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d)?;
        let dir = if cfg!(windows) { d } else { d.canonicalize()? }; // (Windows: no \\?\ path)
        let mut env = BTreeMap::new();
        for k in KEEP_ENV {
            if let Some(v) = std::env::var_os(k) {
                env.insert(OsString::from(k), v);
            }
        }
        // git's first branch the same on every machine: the Mac's /usr/bin/git (Command Line Tools' own gitconfig) starts main, Linux's and
        // Homebrew's master (12/14: signed red on the Mac only, origin's HEAD a main that never moved). Above every config file
        for (k, v) in [("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "init.defaultBranch"), ("GIT_CONFIG_VALUE_0", "master")] {
            env.insert(OsString::from(k), OsString::from(v));
        }
        let mut t = Ctx { name: name.into(), repo: repo.into(), kit_rs: kit_rs.into(), home: dir.join("home"), cwd: dir.clone(), dir, env, steps, gold: RefCell::new(None), gold_new: RefCell::new(BTreeMap::new()), pass: Cell::new(0), fail: Cell::new(0), out: RefCell::new(String::new()), keep: Cell::new(false), path0: OsString::new() };
        let (bin, fakes) = (t.bin(), t.fakes());
        std::fs::create_dir_all(&bin)?;
        // Herdr's hc here is never asked (kit add / rm / sync tell the open agents through it): this one knows of no terminal
        crate::fake::place(&fakes, "hc", "hc-none", "")?;
        let sys = std::env::var_os("PATH").unwrap_or_default();
        if cfg!(windows) {
            // (Codex, omp are only written when found: hidden, lib.ps1's)
            let hide = |d: &Path| ["codex", "codex.cmd", "codex.exe", "omp", "omp.exe"].iter().any(|f| d.join(f).exists());
            let sys = std::env::join_paths(std::env::split_paths(&sys).filter(|d| !hide(d))).unwrap_or_default();
            t.env.insert("PATH".into(), std::env::join_paths([bin, fakes].into_iter().chain(std::env::split_paths(&sys))).unwrap_or_default());
        } else {
            // a Codex installed here: this one says it trusts kit's hooks; a Claude: older than kit's MCP plugin wants (lib.sh's)
            if crate::fake::which("codex", &sys).is_some() {
                crate::fake::place(&fakes, "codex", "codex-trusted", "")?;
            }
            if let Some(c) = crate::fake::which("claude", &sys) {
                crate::fake::place(&fakes, "claude", "claude-old", &c.to_string_lossy())?;
            }
            t.env.insert("PATH".into(), std::env::join_paths([bin, fakes].into_iter().chain(std::env::split_paths(&sys))).unwrap_or_default());
        }
        t.path0 = t.env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        // (lib.sh, lib.ps1: kit looks at neither the caller's Herdr tab and Claude nor above this process, and sends nothing)
        for (k, v) in [("KIT_TAB_PARENTS", "0"), ("KIT_TRANSCRIPT_CHECK", "0"), ("KIT_PUSH_AUTO", "0"), ("KIT_RECHECK_SEC", "0"), ("KIT_DUE_TIMER", "0"), ("KIT_PATROL_KEEP", "0")] {
            t.env.insert(k.into(), v.into());
        }
        t.env.insert("KIT_PROC_TOP".into(), std::process::id().to_string().into());
        // kit-rs's own calls back to kit (kit task goal, task done…) find this kit-rs (hooks.rs kit_exe)
        t.env.insert("KIT_RS".into(), kit_rs.into());
        // run.sh's KIT_RS_AS_BASH for these (kit-rs as bash's: what only kit-rs does left out where the two were compared)
        if matches!(name, "rs" | "rs-write" | "rs-office" | "rs-hooks" | "rs-gen" | "rs-addrm" | "rs-run") {
            t.env.insert("KIT_RS_AS_BASH".into(), "1".into());
        }
        if !cfg!(windows) {
            // kit's folder: the repo's unix/ (its .rev, templates/ and VERSION above it), not the one this kit-rs was built in
            let u = t.repo.join("unix");
            t.env.insert("KIT_RS_LIB".into(), u.clone().into());
            t.env.insert("KIT_LIB".into(), u.into());
            // kit as a program (kit_sh): ~/.local/bin/kit is a link to kit-rs; here a script that becomes it (exec), KIT_RS's
            // (a section's wrapper) else this one, in the repo's unix/ unless KIT_RS_LIB says another
            let k = t.kit_sh();
            std::fs::create_dir_all(t.dir.join("kitbin"))?;
            std::fs::write(&k, format!("#!/bin/sh\nKIT_RS_LIB=${{KIT_RS_LIB:-{u}}}; export KIT_RS_LIB\nexec \"${{KIT_RS:-{r}}}\" \"$@\"\n", u = t.repo.join("unix").display(), r = t.kit_rs.display()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&k, std::fs::Permissions::from_mode(0o755))?;
            }
        } else {
            t.env.insert("KIT_RS_PS1".into(), t.repo.join("windows").join("kit.ps1").into());
        }
        t.set_home("home");
        t.fixture();
        Ok(t)
    }

    pub fn win(&self) -> bool {
        cfg!(windows)
    }
    pub fn mac(&self) -> bool {
        cfg!(target_os = "macos")
    }
    /// the section's own folder (lib.sh's T)
    pub fn dir(&self) -> PathBuf {
        self.dir.clone()
    }
    pub fn home(&self) -> PathBuf {
        self.home.clone()
    }
    /// the first folder on PATH (fake programs: a .cmd on Windows, a script elsewhere)
    pub fn bin(&self) -> PathBuf {
        self.dir.join("bin")
    }
    /// PATH: DIRS first, then as Ctx::new made it (bin(), fakes(), the runner's); what hc_on, hc_there put there gone too
    pub fn path_first(&mut self, dirs: &[&Path]) {
        let p = std::env::join_paths(dirs.iter().map(|d| d.to_path_buf()).chain(std::env::split_paths(&self.path0))).unwrap_or_default();
        self.env.insert("PATH".into(), p);
    }
    /// PATH back to Ctx::new's
    pub fn path_reset(&mut self) {
        self.env.insert("PATH".into(), self.path0.clone());
    }
    /// the runner's fakes every section has (on PATH after bin())
    pub fn fakes(&self) -> PathBuf {
        self.dir.join("fakes")
    }
    /// the team source (kit init's argument)
    pub fn team(&self) -> String {
        self.dir.join("team").to_string_lossy().into_owned()
    }
    /// the kit-rs this run tests
    pub fn kit_rs(&self) -> PathBuf {
        self.kit_rs.clone()
    }
    /// kit as the agents run it (unix: ~/.local/bin/kit, a link to kit-rs): a script in the section's folder that execs KIT_RS
    /// (else kit_rs()), kit's folder the repo's unix/ unless KIT_RS_LIB says another
    pub fn kit_sh(&self) -> PathBuf {
        self.dir.join("kitbin/kit")
    }
    /// the repo's root (tests/, unix/, windows/)
    pub fn repo(&self) -> PathBuf {
        self.repo.clone()
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    /// kit's VERSION, its blanks taken off
    pub fn ver(&self) -> String {
        self.read(&self.repo.join("VERSION")).trim().to_string()
    }
    /// the folder kit (and every program a section runs) runs in from now: the section's own (dir()) until one is given
    pub fn cd(&mut self, d: impl AsRef<Path>) {
        self.cwd = d.as_ref().to_path_buf();
    }

    /// HOME (and Windows' USERPROFILE, APPDATA, LOCALAPPDATA) a new folder NAME in the section's
    pub fn set_home(&mut self, name: &str) {
        let h = self.dir.join(name);
        let _ = std::fs::create_dir_all(&h);
        if cfg!(windows) {
            let _ = std::fs::create_dir_all(h.join("AppData").join("Local"));
            self.env("USERPROFILE", &h);
            self.env("APPDATA", h.join("AppData").join("Roaming"));
            self.env("LOCALAPPDATA", h.join("AppData").join("Local"));
        }
        self.env("HOME", &h);
        self.env("KIT_DISK_LOW_PCT", "0"); // (#785: the patrol's disk upkeep judges the machine's disk, not the test's)
        self.env("KIT_TAB_NAMES", "0"); // (#601: nor names the tabs of the machine's Herdr window)
        self.home = h;
    }
    pub fn env(&mut self, name: &str, val: impl AsRef<OsStr>) {
        self.env.insert(name.into(), val.as_ref().into());
    }
    /// NAME as the section's programs get it
    pub fn getenv(&self, name: &str) -> Option<&OsStr> {
        self.env.get(OsStr::new(name)).map(|v| v.as_os_str())
    }
    pub fn unenv(&mut self, name: &str) {
        self.env.remove(OsStr::new(name));
    }

    /// write TEXT to PATH (its folders made)
    pub fn w(&self, p: impl AsRef<Path>, text: impl AsRef<[u8]>) {
        let p = p.as_ref();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // a link there (a fake: the runner's own exe; Windows: a hard link, NAME.fake next to it) taken away first, not written through
        let fake = p.file_stem().zip(p.parent()).is_some_and(|(n, d)| d.join(format!("{}.fake", n.to_string_lossy())).is_file());
        if fake || std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
            let _ = std::fs::remove_file(p);
        }
        std::fs::write(p, text).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    }
    /// PATH's text ("" when there is none)
    pub fn read(&self, path: impl AsRef<Path>) -> String {
        std::fs::read(path.as_ref()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }

    /// a step: NAME passed when OK; failed: "FAIL: NAME" and VALS (each cut to 400 bytes, the whole of a longer one in a file
    /// kept after the run, its path said)
    pub fn check(&self, name: &str, ok: bool, vals: &[&dyn Val]) {
        // #598: one ITEM line a check (the runner prints them with KIT_TEST_ITEMS=1, app-ci's per-step items): name, how (none), result, state
        self.say(&format!("ITEM\t{}\t\t{}\t{}", name.replace(['\t', '\n', '\r'], " "), if ok { "過" } else { "沒過" }, if ok { "ok" } else { "fail" }));
        if ok {
            self.pass.set(self.pass.get() + 1);
            if self.steps {
                self.say(&format!("ok: {name}"));
            }
            return;
        }
        self.fail.set(self.fail.get() + 1);
        self.say(&format!("FAIL: {name}"));
        for (i, v) in vals.iter().enumerate() {
            let x = v.val();
            let mut cut = x.len().min(400);
            while !x.is_char_boundary(cut) {
                cut -= 1;
            }
            self.say(&format!("  ${}={}", i + 1, x[..cut].replace('\n', "⏎")));
            if x.len() > 400 {
                let d = std::env::temp_dir().join("kit-test-vals");
                let f = d.join(format!("{}-{}-{}.txt", self.dir.file_name().unwrap_or_default().to_string_lossy(), self.fail.get(), i + 1));
                if std::fs::create_dir_all(&d).is_ok() && std::fs::write(&f, &x).is_ok() {
                    self.say(&format!("    （完整的值：{}）", f.display()));
                }
            }
        }
    }
    /// a step: VALUE the same as tests/gold/<section>/<unix|windows>.txt's NAME (one name a step), both with this run's own
    /// words as @NAME@ (gold_norm); not: the first place they differ said. KIT_GOLD=update: VALUE kept there instead (the whole
    /// file written again at the section's end: what this run gave), the step passed
    pub fn gold(&self, name: &str, value: &str) {
        let v = self.gold_norm(value);
        if std::env::var("KIT_GOLD").as_deref() == Ok("update") {
            self.gold_new.borrow_mut().insert(name.into(), v);
            return self.check(name, true, &[]);
        }
        let g = self.gold.borrow_mut().get_or_insert_with(|| unpack(&self.read(&self.gold_file()))).get(name).cloned();
        let Some(g) = g else {
            return self.check(name, false, &[&format!("no gold {name} in {} (KIT_GOLD=update makes it)", self.gold_file().display())]);
        };
        if g == v {
            return self.check(name, true, &[]);
        }
        let at = g.char_indices().zip(v.chars()).find(|((_, a), b)| a != b).map(|((i, _), _)| i).unwrap_or(g.len().min(v.len()));
        let cut = |x: &str| {
            let mut a = at.saturating_sub(40);
            while !x.is_char_boundary(a) {
                a -= 1;
            }
            x[a..].chars().take(100).collect::<String>()
        };
        self.check(name, false, &[&format!("gold and this run differ at byte {at}: gold 「{}」 now 「{}」", cut(&g), cut(&v)), &g, &v]);
    }
    /// this section's gold file
    pub fn gold_file(&self) -> PathBuf {
        self.repo.join("tests/gold").join(&self.name).join(if cfg!(windows) { "windows.txt" } else { "unix.txt" })
    }
    /// TEXT with this run's own words written @NAME@: the section's folder @T@ and its name @TB@, kit's @KIT@ (each as it is, with
    /// / for \\, and with \\ doubled as JSON writes it), kit's VERSION @VER@, kit-rs's commit @COMMIT@ (its first 12: @CS@), this
    /// machine's name @H@ (not after a letter, digit, . / or -, nor before a letter, digit, . or -: a host called home leaves
    /// /home/ alone), the user @U@ and kit's version @VER@ (the same, / allowed before)
    pub fn gold_norm(&self, text: &str) -> String {
        static WHO: std::sync::OnceLock<(String, String, String)> = std::sync::OnceLock::new();
        let (host, user, commit) = WHO.get_or_init(|| {
            let o = |p: &Path, a: &[&str]| Command::new(p).args(a).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
            let h = o(Path::new("hostname"), &[]);
            let u = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
            (h.split('.').next().unwrap_or("").to_string(), u, o(&self.kit_rs, &["--commit"]))
        });
        let mut plain: Vec<(String, &str)> = Vec::new();
        for (p, tok) in [(self.dir.to_string_lossy().into_owned(), "@T@"), (self.repo.to_string_lossy().into_owned(), "@KIT@")] {
            for v in [p.clone(), p.replace('\\', "/"), p.replace('\\', "\\\\")] {
                plain.push((v, tok));
            }
        }
        plain.push((self.dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), "@TB@"));
        if commit.len() >= 12 {
            plain.push((commit.clone(), "@COMMIT@"));
            plain.push((commit[..12].to_string(), "@CS@"));
        }
        plain.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        plain.dedup_by(|a, b| a.0 == b.0);
        let mut t = text.to_string();
        for (v, tok) in plain.iter().filter(|(v, _)| !v.is_empty()) {
            t = t.replace(v.as_str(), tok);
        }
        let w = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        t = bounded(&t, host, "@H@", |c| w(c) || c == '/', w);
        t = bounded(&t, &self.ver(), "@VER@", w, w);
        bounded(&t, user, "@U@", w, w)
    }
    /// KIT_GOLD=update: what this run gave, written to the gold file (the runner calls it at the section's end)
    pub fn gold_end(&self) {
        let n = self.gold_new.borrow();
        if n.is_empty() {
            return;
        }
        let f = self.gold_file();
        let mut s = String::new();
        for (k, v) in n.iter() {
            let e = esc(v);
            s += &format!("@@gold {k} {}\n{e}\n", e.len());
        }
        self.w(&f, s);
        self.say(&format!("kit: gold kept in {} ({} steps)", f.strip_prefix(&self.repo).unwrap_or(&f).display(), n.len()));
    }
    /// the section can't run here (app-ci counts "[段] skip: …")
    pub fn skip(&self, why: &str) {
        self.say(&format!("skip: {why}"));
    }
    /// a line of the section's output
    pub fn say(&self, l: &str) {
        let mut o = self.out.borrow_mut();
        o.push_str(l);
        o.push('\n');
    }
    /// passed, failed, the output: the runner's
    pub fn result(&self) -> (u32, u32, String) {
        (self.pass.get(), self.fail.get(), self.out.borrow().clone())
    }
    pub fn fail_one(&self, l: &str) {
        self.fail.set(self.fail.get() + 1);
        self.say(&format!("ITEM\t{}\t\t沒過\tfail", l.replace(['\t', '\n', '\r'], " ")));
        self.say(&format!("FAIL: {l}"));
    }

    /// kit ARGS: kit-rs, with the environment its launcher gives it, in the section's folder. It said 3 (bash or kit.ps1 would
    /// do it): a failure of its own
    pub fn kit(&self, args: &[&str]) -> Out {
        self.kit_with(None, None, true, args)
    }
    /// kit-rs's path (to start several at once)
    pub fn kit_exe(&self) -> &Path {
        &self.kit_rs
    }
    /// kit ARGS (2>&1), stopped after SECS seconds: then exit 124 (lib.sh's capped; killed any other way: 124 too)
    pub fn kit_capped(&self, secs: u64, args: &[&str]) -> Out {
        run_cap(self.kit_cmd(None, args), None, true, Some(std::time::Duration::from_secs(secs)))
    }
    /// PROG ARGS (2>&1) the same way
    pub fn run_capped(&self, secs: u64, prog: &str, args: &[&str]) -> Out {
        let mut c = self.cmd(Path::new(prog));
        c.args(args);
        run_cap(c, None, true, Some(std::time::Duration::from_secs(secs)))
    }
    /// the section's folder kept after it (the runner's --keep, when it failed)
    pub fn keep_dir(&self) {
        self.keep.set(true);
    }
    /// kit ARGS's stdout alone (2>/dev/null: what programs read)
    pub fn kit_out(&self, args: &[&str]) -> Out {
        self.kit_with(None, None, false, args)
    }
    /// kit ARGS' stdout, the bytes as they are
    pub fn kit_bytes(&self, args: &[&str]) -> Vec<u8> {
        self.kit_cmd(None, args).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default()
    }
    /// kit ARGS with INPUT on its stdin (2>&1)
    pub fn kit_in(&self, input: &str, args: &[&str]) -> Out {
        self.kit_with(None, Some(input), true, args)
    }
    /// kit ARGS, its stdout and stderr apart (a gold compares each, not their order)
    pub fn kit2(&self, args: &[&str]) -> Out2 {
        self.kit2_in(&[], args)
    }
    /// kit2 with INPUT on its stdin
    pub fn kit2_in(&self, input: &[u8], args: &[&str]) -> Out2 {
        let mut c = self.kit_cmd(None, args);
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        match c.spawn() {
            Ok(mut ch) => {
                if let Some(mut si) = ch.stdin.take() {
                    let i = input.to_vec();
                    std::thread::spawn(move || {
                        use std::io::Write;
                        let _ = si.write_all(&i);
                    });
                }
                ch.wait_with_output().map(|o| Out2 { rc: o.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&o.stdout).into(), err: String::from_utf8_lossy(&o.stderr).into() })
            }
            Err(e) => Err(e),
        }
        .unwrap_or_else(|e| Out2 { rc: -1, out: String::new(), err: format!("(not started: {e})") })
    }
    /// kit ARGS with PATH only DIRS, bin() and the fake hc's folder (a program not found)
    pub fn kit_path(&self, dirs: &[&Path], args: &[&str]) -> Out {
        let p = std::env::join_paths(dirs.iter().map(|d| d.to_path_buf()).chain([self.bin(), self.fakes()])).unwrap_or_default();
        self.kit_with(Some(p), None, true, args)
    }
    /// kit_path's stdout alone
    pub fn kit_path_out(&self, dirs: &[&Path], args: &[&str]) -> Out {
        let p = std::env::join_paths(dirs.iter().map(|d| d.to_path_buf()).chain([self.bin(), self.fakes()])).unwrap_or_default();
        self.kit_with(Some(p), None, false, args)
    }
    fn kit_with(&self, path: Option<OsString>, input: Option<&str>, err: bool, args: &[&str]) -> Out {
        run(self.kit_cmd(path, args), input, err)
    }
    fn kit_cmd(&self, path: Option<OsString>, args: &[&str]) -> Command {
        // kit-rs straight, as ~/.local/bin/kit runs it (Windows: as lib.ps1's Rs-Run ran it, kit.cmd's environment: below)
        let mut c = self.cmd(&self.kit_rs);
        c.args(args);
        if let Some(p) = path {
            c.env("PATH", p);
        }
        if cfg!(windows) {
            // kit.cmd: HOME is USERPROFILE; AGENTKIT_CONFIG when not set
            let h = self.env.get(OsStr::new("USERPROFILE")).cloned().unwrap_or_default();
            c.env("HOME", &h);
            if !self.env.contains_key(OsStr::new("AGENTKIT_CONFIG")) {
                let mut a = h;
                a.push("/.config/agentkit");
                c.env("AGENTKIT_CONFIG", a);
            }
        }
        c
    }
    /// git -C DIR ARGS: its stdout, the new lines at the end gone
    pub fn git(&self, dir: &Path, args: &[&str]) -> String {
        let mut c = self.cmd(Path::new("git"));
        c.arg("-C").arg(dir).args(args);
        run(c, None, false).text
    }
    /// everything in DIR committed (a fixed author)
    pub fn git_commit(&self, dir: &Path, msg: &str) -> String {
        self.git(dir, &["add", "-A"]);
        self.git(dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", msg])
    }
    /// (#825) the source in SRC committed as it is (a git repo made when it is not one) and that commit signed for it (its
    /// folder's name), as kit approve leaves it on the computer that signs: approved.txt and its .sig in the section's folder,
    /// state.tsv's sign approvals and key; false: no ssh-keygen -Y sign here
    pub fn sign_src(&self, src: &Path) -> bool {
        let d = self.dir.join("signsrc");
        let key = d.join("key");
        if !key.exists() {
            let _ = std::fs::create_dir_all(&d);
            if self.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", "approver", "-f", &key.to_string_lossy()]).rc != 0 {
                return false;
            }
        }
        let conf = self.env.get(OsStr::new("AGENTKIT_CONFIG")).map(PathBuf::from).unwrap_or_else(|| self.home.join(".config/agentkit"));
        let st = conf.join("state.tsv");
        let have = std::fs::read_to_string(&st).unwrap_or_default();
        if !have.contains("sign\tkey\t") {
            let _ = std::fs::create_dir_all(&conf);
            self.w(&st, format!("{have}sign\tapprovals\t{}\nsign\tkey\t{}\n", d.display(), key.display()));
        }
        if !src.join(".git").exists() {
            self.git(src, &["init", "-q"]);
        }
        self.git_commit(src, "signed");
        let head = self.git(src, &["rev-parse", "HEAD"]);
        let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.w(d.join("approved.txt"), format!("serial: 1\n{name} {}\n", head.trim()));
        let _ = std::fs::remove_file(d.join("approved.txt.sig"));
        self.run("ssh-keygen", &["-Y", "sign", "-q", "-f", &key.to_string_lossy(), "-n", "agentkit", &d.join("approved.txt").to_string_lossy()]).rc == 0
            && d.join("approved.txt.sig").exists()
    }
    /// (#825) sign_src's folder (approved.txt and its .sig) and kit's config folder
    pub fn sign_dirs(&self) -> (PathBuf, PathBuf) {
        let conf = self.env.get(OsStr::new("AGENTKIT_CONFIG")).map(PathBuf::from).unwrap_or_else(|| self.home.join(".config/agentkit"));
        (self.dir.join("signsrc"), conf)
    }
    /// (#825) an allowed_signers file for machine.yaml's signers: sign_src's key, or (OTHER) a key that signed nothing
    pub fn signers_file(&self, other: bool) -> PathBuf {
        let (d, _) = self.sign_dirs();
        let key = if other { d.join("other") } else { d.join("key") };
        if !key.exists() {
            self.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", "other", "-f", &key.to_string_lossy()]);
        }
        let f = d.join(if other { "signers-other" } else { "signers" });
        self.w(&f, format!("approver namespaces=\"agentkit\" {}", self.read(&key.with_extension("pub"))));
        f
    }
    /// PROG ARGS in the section's environment and folder (2>&1)
    pub fn run(&self, prog: &str, args: &[&str]) -> Out {
        let mut c = self.cmd(Path::new(prog));
        c.args(args);
        run(c, None, true)
    }
    pub fn cmd(&self, prog: &Path) -> Command {
        let mut c = Command::new(prog);
        c.env_clear().envs(&self.env).current_dir(&self.cwd);
        c
    }

    /// the kit task sections' start (lib.sh's task_setup, lib.ps1's Task-Setup): in dir()/task, two tabs (t7 dev, t8 qa), a git
    /// repo My.Repo (the folder now: cd), AGENTKIT_CONFIG task/conf, a fake hc in task/fakehc (not on PATH: hc_on() puts it
    /// there; it logs its arguments to task/fakehc/log, hc_log()), TASK_ACTMANY=1000
    pub fn task_setup(&mut self) {
        let tk = self.dir.join("task");
        let w = tk.join("My.Repo");
        let _ = std::fs::create_dir_all(&w);
        self.git(&w, &["init", "-q"]);
        self.w(&tk.join("conf/tabs/t7/tab.tsv"), "agent\tdev\n");
        self.w(&tk.join("conf/tabs/t8/tab.tsv"), "agent\tqa\n");
        let fh = tk.join("fakehc");
        self.w(&fh.join("log"), "");
        crate::fake::place(&fh.join("bin"), "hc", "hc-task", &fh.to_string_lossy()).expect("fake hc");
        self.env("FH", &fh);
        self.env("AGENTKIT_CONFIG", tk.join("conf"));
        self.env("TASK_ACTMANY", "1000");
        self.unenv("HC_TERMINAL_ID");
        self.unenv("KIT_TAB");
        self.cd(&w);
    }
    /// task_setup's folder (dir()/task: conf, My.Repo, fakehc)
    pub fn task_dir(&self) -> PathBuf {
        self.dir.join("task")
    }
    /// task_setup's fake hc first on PATH (lib.ps1's $withHc)
    pub fn hc_on(&mut self) {
        let p = self.env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        let p = std::env::join_paths(std::iter::once(self.task_dir().join("fakehc/bin")).chain(std::env::split_paths(&p))).unwrap_or_default();
        self.env.insert("PATH".into(), p);
    }
    /// ... and off it again ($noHc)
    pub fn hc_off(&mut self) {
        let f = self.task_dir().join("fakehc/bin");
        let p = self.env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        let p = std::env::join_paths(std::env::split_paths(&p).filter(|x| *x != f)).unwrap_or_default();
        self.env.insert("PATH".into(), p);
    }
    /// what the fake hc was asked, a line a call (a time HH:MM in it taken out)
    pub fn hc_log(&self) -> Vec<String> {
        self.read(&self.task_dir().join("fakehc/log")).lines().filter(|l| !l.is_empty()).map(String::from).collect()
    }
    /// a fake hc that runs a command on another machine (win-same-c's), first on PATH: its arguments logged (| between them, a
    /// line a call: hc_take()); FHRC set: "no route" on stderr and that exit code; else "there: " and the words after -- and
    /// the machine
    pub fn hc_there(&mut self) {
        let fh = self.dir.join("fakehc");
        crate::fake::place(&fh.join("bin"), "hc", "hc-there", "").expect("fake hc");
        self.env("FH", &fh);
        let p = self.env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        let p = std::env::join_paths(std::iter::once(fh.join("bin")).chain(std::env::split_paths(&p))).unwrap_or_default();
        self.env.insert("PATH".into(), p);
    }
    /// no fake hc of hc_there's or task_setup's on PATH: the one that knows of no terminal answers (every section's)
    pub fn hc_none(&mut self) {
        let (a, b) = (self.dir.join("fakehc/bin"), self.task_dir().join("fakehc/bin"));
        let p = self.env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        let p = std::env::join_paths(std::env::split_paths(&p).filter(|x| *x != a && *x != b)).unwrap_or_default();
        self.env.insert("PATH".into(), p);
    }
    /// the fake hc's log (FH's: hc_there's or task_setup's) as it is, then taken away
    pub fn hc_take(&self) -> String {
        let f = PathBuf::from(self.env.get(OsStr::new("FH")).cloned().unwrap_or_default()).join("log");
        let s = self.read(&f);
        let _ = std::fs::remove_file(&f);
        s
    }

    // ---------- fixture sources and the user's own files (lib.sh / lib.ps1: every section starts with them) ----------
    fn fixture(&mut self) {
        let (tp, team) = (self.dir.join("third-party"), self.dir.join("team"));
        self.w(&tp.join("skills/gerrit-workflow/SKILL.md"), "---\nname: gerrit-workflow\ndescription: upstream\n---\nupstream body\n");
        self.w(&tp.join("skills/gerrit-workflow/LICENSE"), "Apache-2.0\n");
        self.w(&
            team.join("kit.yaml"),
            format!("name: team\ninclude: [{}]\nallowed_hosts: [gitea.example]\nrequired:\n  rules: [security]\n  tools:\n    deny: [mcp__gerrit__submit_change]\nrecommended:\n  rules:  [coding-style]\n  skills: [gerrit-workflow]\n", tp.display()),
        );
        self.w(&team.join("rules/security.md"), "Never paste secrets.\n");
        self.w(&team.join("rules/coding-style.md"), "Use 4 spaces.\n");
        self.w(&team.join("rules/gerrit-flow.md"), "Only comment, never submit.\n");
        self.w(&team.join("skills/gerrit-review/SKILL.md"), "---\nname: gerrit-review\ndescription: review a change\n---\nhow to review\n");
        self.w(&
            team.join("mcp/gerrit.yaml"),
            "name: gerrit\ncommand: uvx\nargs: [--index-url, \"https://pypi.example/simple\", gerrit-mcp-server==1.0]\nenv:\n  GERRIT_CONFIG: ${HOME}/.config/gerrit/gerrit_config.json   # expanded by Claude, not kit\n",
        );
        self.w(&
            team.join("agents/gerrit.md"),
            "---\nname: gerrit\ndescription: Gerrit helper\nrules:  [gerrit-flow]\nskills: [gerrit-review]\nmcp:    [gerrit]\ntools:\n  only: [Read, Grep, Glob]\n  deny: [mcp__gerrit__submit_change]\n---\nYou are the Gerrit helper.\n",
        );
        let h = self.home.clone();
        self.w(&h.join(".claude/skills/my-own/SKILL.md"), "my own skill\n");
        self.w(&h.join(".claude/CLAUDE.md"), "# My notes\nBe brief.\n");
        self.w(&h.join(".claude/settings.json"), "{\n  \"model\": \"opus\",\n  \"permissions\": {\n    \"deny\": [\n      \"Bash(rm -rf:*)\"\n    ]\n  }\n}\n");
        // (lib.ps1's has a <a&b> more than lib.sh's: each OS its own, as the old sections had)
        let note = if cfg!(windows) { "中文 \\\"q\\\" <a&b>" } else { "中文 \\\"q\\\"" };
        self.w(&h.join(".claude.json"), format!("{{\n  \"numStartups\": 5,\n  \"projects\": {{\n    \"/x\": {{\n      \"note\": \"{note}\"\n    }}\n  }}\n}}"));
        chmod(&h.join(".claude.json"), 0o600);
        let _ = std::fs::copy(h.join(".claude.json"), self.dir.join("claude.json.orig"));
    }
    /// what the sections before it left in the team source, for a section that started later in the old one-file run
    pub fn team_later(&self) {
        let team = self.dir.join("team");
        let s = team.join("skills/gerrit-review/SKILL.md");
        self.w(&s, self.read(&s) + "team change\nteam change 2\nhook change\nsecond change\n");
        self.w(&team.join("skills/team-build/SKILL.md"), "---\nname: team-build\ndescription: b\n---\nx\n");
        self.w(&self.dir.join("extra-src/rules/extra-rule.md"), "Extra rule.\n");
        let k = self.read(&team.join("kit.yaml"));
        let k: String = k.lines().map(|l| match l.strip_prefix("include: [").and_then(|x| x.strip_suffix(']')) {
            Some(x) => format!("include: [{x}, ../extra-src]\n"),
            None => format!("{l}\n"),
        }).collect();
        self.w(&team.join("kit.yaml"), k);
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        if !self.keep.get() {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

/// C run: its stdout, and stderr into the same pipe (2>&1) when ERR, else thrown away; INPUT its stdin (none: nothing)
fn run(c: Command, input: Option<&str>, err: bool) -> Out {
    run_cap(c, input, err, None)
}
/// ... stopped after CAP: rc 124 (as killed by a signal), what it wrote till then (its children still writing: 2 s more)
fn run_cap(mut c: Command, input: Option<&str>, err: bool, cap: Option<std::time::Duration>) -> Out {
    let (mut r, w) = match std::io::pipe() {
        Ok(p) => p,
        Err(e) => return Out { rc: -1, text: format!("(pipe: {e})") },
    };
    if err {
        c.stderr(w.try_clone().expect("pipe"));
    } else {
        c.stderr(Stdio::null());
    }
    c.stdout(w).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    let ch = c.spawn();
    drop(c); // (its copies of the pipe's write end: else the read below never ends)
    let mut ch = match ch {
        Ok(ch) => ch,
        Err(e) => return Out { rc: -1, text: format!("(not started: {e})") },
    };
    if let (Some(i), Some(mut si)) = (input, ch.stdin.take()) {
        let i = i.to_string();
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = si.write_all(i.as_bytes());
        });
    }
    let (b, rc) = match cap {
        None => {
            let mut b = Vec::new();
            let _ = r.read_to_end(&mut b);
            (b, ch.wait().ok().and_then(|s| s.code()).unwrap_or(-1))
        }
        Some(cap) => {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut b = Vec::new();
                let _ = r.read_to_end(&mut b);
                let _ = tx.send(b);
            });
            let end = std::time::Instant::now() + cap;
            let st = loop {
                match ch.try_wait() {
                    Ok(Some(st)) => break Some(st),
                    Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(20)),
                    _ => {
                        let _ = ch.kill();
                        let _ = ch.wait();
                        break None;
                    }
                }
            };
            let rc = st.and_then(|s| s.code()).filter(|&c| c < 128).unwrap_or(124);
            (rx.recv_timeout(if st.is_some() { cap.max(std::time::Duration::from_secs(10)) } else { std::time::Duration::from_secs(2) }).unwrap_or_default(), rc)
        }
    };
    let mut text = String::from_utf8_lossy(&b).replace("\r\n", "\n");
    while text.ends_with('\n') {
        text.pop();
    }
    Out { rc, text }
}

#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}


/// V's text in a gold file: \ CR and the other control characters but TAB and LF as \xHH
fn esc(v: &str) -> String {
    let mut o = String::new();
    for c in v.chars() {
        match c {
            '\\' | '\r' | '\x7f' => o += &format!("\\x{:02X}", c as u32),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' => o += &format!("\\x{:02X}", c as u32),
            c => o.push(c),
        }
    }
    o
}
/// a gold file's steps: "@@gold NAME BYTES" and its BYTES of text (esc's) and a new line, each
fn unpack(f: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    let mut r = f;
    while let Some(x) = r.strip_prefix("@@gold ") {
        let Some((h, rest)) = x.split_once('\n') else { break };
        let Some((name, n)) = h.rsplit_once(' ') else { break };
        let n: usize = n.parse().unwrap_or(0);
        let Some(body) = rest.get(..n) else { break };
        let mut b = Vec::new();
        let mut i = 0;
        let bb = body.as_bytes();
        while i < bb.len() {
            if bb[i] == b'\\' && i + 3 < bb.len() && bb[i + 1] == b'x' {
                if let Ok(v) = u8::from_str_radix(&body[i + 2..i + 4], 16) {
                    b.push(v);
                    i += 4;
                    continue;
                }
            }
            b.push(bb[i]);
            i += 1;
        }
        m.insert(name.to_string(), String::from_utf8_lossy(&b).into_owned());
        r = rest.get(n..).unwrap_or("").strip_prefix('\n').unwrap_or("");
    }
    m
}
/// T with each V that BEFORE does not take before it and AFTER after it written TOK
fn bounded(t: &str, v: &str, tok: &str, before: impl Fn(char) -> bool, after: impl Fn(char) -> bool) -> String {
    if v.is_empty() {
        return t.to_string();
    }
    let mut o = String::new();
    let mut last = 0;
    for (i, _) in t.match_indices(v) {
        if i < last {
            continue;
        }
        let b = t[..i].chars().next_back().is_some_and(&before);
        let a = t[i + v.len()..].chars().next().is_some_and(&after);
        if !b && !a {
            o += &t[last..i];
            o += tok;
            last = i + v.len();
        }
    }
    o + &t[last..]
}

// ---------- a JSON value to compare as the old sections' python did (d == {...}: an object's keys in any order); g6's jv.rs ----------
#[derive(Debug, Clone)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
    /// not JSON, or not there: equal to nothing
    Bad,
}
static BAD: J = J::Bad;

impl PartialEq for J {
    fn eq(&self, o: &J) -> bool {
        match (self, o) {
            (J::Null, J::Null) => true,
            (J::Bool(a), J::Bool(b)) => a == b,
            (J::Num(a), J::Num(b)) => a == b,
            (J::Str(a), J::Str(b)) => a == b,
            (J::Arr(a), J::Arr(b)) => a == b,
            // (python's dict ==: the same keys and values, in any order)
            (J::Obj(a), J::Obj(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2)),
            _ => false,
        }
    }
}
impl std::ops::Index<&str> for J {
    type Output = J;
    fn index(&self, k: &str) -> &J {
        match self {
            J::Obj(m) => m.iter().find(|(x, _)| x == k).map(|(_, v)| v).unwrap_or(&BAD),
            _ => &BAD,
        }
    }
}
impl std::ops::Index<usize> for J {
    type Output = J;
    fn index(&self, i: usize) -> &J {
        match self {
            J::Arr(a) => a.get(i).unwrap_or(&BAD),
            _ => &BAD,
        }
    }
}
impl std::fmt::Display for J {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl J {
    /// a string's text ("" for anything else)
    pub fn s(&self) -> &str {
        if let J::Str(s) = self { s } else { "" }
    }
    /// a number as i64 (i64::MIN for anything else)
    pub fn n(&self) -> i64 {
        if let J::Num(n) = self { *n as i64 } else { i64::MIN }
    }
    pub fn arr(&self) -> &[J] {
        if let J::Arr(a) = self { a } else { &[] }
    }
    /// an object's keys in their order
    pub fn keys(&self) -> Vec<&str> {
        if let J::Obj(m) = self { m.iter().map(|(k, _)| k.as_str()).collect() } else { Vec::new() }
    }
    pub fn has(&self, k: &str) -> bool {
        matches!(self, J::Obj(m) if m.iter().any(|(x, _)| x == k))
    }
    pub fn ok(&self) -> bool {
        !matches!(self, J::Bad)
    }
    pub fn is_null(&self) -> bool {
        matches!(self, J::Null)
    }
    pub fn len(&self) -> usize {
        match self {
            J::Arr(a) => a.len(),
            J::Obj(m) => m.len(),
            _ => 0,
        }
    }
}

/// JSON text as a value (blanks around it allowed); J::Bad when it is not one value
pub fn jp(s: &str) -> J {
    let b = s.as_bytes();
    let mut i = 0;
    match val(b, &mut i) {
        Some(v) => {
            ws(b, &mut i);
            if i == b.len() { v } else { J::Bad }
        }
        None => J::Bad,
    }
}
/// a file's JSON (J::Bad: none, or not JSON)
pub fn jf(p: &Path) -> J {
    std::fs::read_to_string(p).map(|s| jp(&s)).unwrap_or(J::Bad)
}
fn ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b" \t\r\n".contains(&b[*i]) {
        *i += 1;
    }
}
fn val(b: &[u8], i: &mut usize) -> Option<J> {
    ws(b, i);
    let c = *b.get(*i)?;
    let lit = |i: &mut usize, w: &[u8], v: J| -> Option<J> {
        if b[*i..].starts_with(w) {
            *i += w.len();
            Some(v)
        } else {
            None
        }
    };
    match c {
        b'n' => lit(i, b"null", J::Null),
        b't' => lit(i, b"true", J::Bool(true)),
        b'f' => lit(i, b"false", J::Bool(false)),
        b'"' => Some(J::Str(st(b, i)?)),
        b'[' => {
            *i += 1;
            let mut a = Vec::new();
            ws(b, i);
            if b.get(*i) == Some(&b']') {
                *i += 1;
                return Some(J::Arr(a));
            }
            loop {
                a.push(val(b, i)?);
                ws(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b']' => {
                        *i += 1;
                        return Some(J::Arr(a));
                    }
                    _ => return None,
                }
            }
        }
        b'{' => {
            *i += 1;
            let mut m = Vec::new();
            ws(b, i);
            if b.get(*i) == Some(&b'}') {
                *i += 1;
                return Some(J::Obj(m));
            }
            loop {
                ws(b, i);
                if b.get(*i) != Some(&b'"') {
                    return None;
                }
                let k = st(b, i)?;
                ws(b, i);
                if b.get(*i) != Some(&b':') {
                    return None;
                }
                *i += 1;
                m.push((k, val(b, i)?));
                ws(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b'}' => {
                        *i += 1;
                        return Some(J::Obj(m));
                    }
                    _ => return None,
                }
            }
        }
        _ => {
            let st0 = *i;
            while *i < b.len() && (b[*i].is_ascii_digit() || b"+-.eE".contains(&b[*i])) {
                *i += 1;
            }
            std::str::from_utf8(&b[st0..*i]).ok()?.parse::<f64>().ok().map(J::Num)
        }
    }
}
fn st(b: &[u8], i: &mut usize) -> Option<String> {
    *i += 1;
    let mut o: Vec<u8> = Vec::new();
    let hex = |i: usize| -> Option<u32> { u32::from_str_radix(std::str::from_utf8(b.get(i..i + 4)?).ok()?, 16).ok() };
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        match c {
            b'"' => return String::from_utf8(o).ok(),
            b'\\' => {
                let e = *b.get(*i)?;
                *i += 1;
                let ch = match e {
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    b'b' => '\u{8}',
                    b'f' => '\u{c}',
                    b'u' => {
                        let mut u = hex(*i)?;
                        *i += 4;
                        if (0xD800..0xDC00).contains(&u) && b.get(*i..*i + 2) == Some(b"\\u") {
                            let l = hex(*i + 2)?;
                            *i += 6;
                            u = 0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00);
                        }
                        char::from_u32(u)?
                    }
                    x => x as char,
                };
                let mut t = [0u8; 4];
                o.extend_from_slice(ch.encode_utf8(&mut t).as_bytes());
            }
            x => o.push(x),
        }
    }
}

/// the runner's PATH with folder P first (PATH="$P:$PATH", nothing left out), for kit_path / kit_path_out
pub fn path_with(p: &Path) -> Vec<PathBuf> {
    std::iter::once(p.to_path_buf()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())).collect()
}
