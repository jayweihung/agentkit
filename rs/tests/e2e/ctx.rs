//! What a Rust section runs in (tests/lib.sh and tests/lib.ps1's part): its own throwaway folder and home, the fixture
//! sources and the user's own files, the checks, kit-rs run with the environment its launcher (unix/kit, kit.cmd) gives it.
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
}

static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl Ctx {
    /// section NAME's: a new folder under the temp folder (links resolved, as kit names source folders: macOS' /var is
    /// /private/var), its home with the user's own files, the fixture sources, a bin first on PATH with a fake hc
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
        let mut t = Ctx { name: name.into(), repo: repo.into(), kit_rs: kit_rs.into(), home: dir.join("home"), cwd: dir.clone(), dir, env, steps, gold: RefCell::new(None), gold_new: RefCell::new(BTreeMap::new()), pass: Cell::new(0), fail: Cell::new(0), out: RefCell::new(String::new()) };
        let bin = t.bin();
        std::fs::create_dir_all(&bin)?;
        // Herdr's hc here is never asked (kit add / rm / sync tell the open agents through it): this one knows of no terminal
        if cfg!(windows) {
            t.w(&bin.join("hc.cmd"), "@exit /b 1\r\n");
        } else {
            t.w(&bin.join("hc"), "#!/bin/sh\nexit 1\n");
            chmod(&bin.join("hc"), 0o755);
        }
        let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap_or_default();
        t.env.insert("PATH".into(), path);
        // (lib.sh, lib.ps1: kit looks at neither the caller's Herdr tab and Claude nor above this process, and sends nothing)
        for (k, v) in [("KIT_TAB_PARENTS", "0"), ("KIT_TRANSCRIPT_CHECK", "0"), ("KIT_PUSH_AUTO", "0")] {
            t.env.insert(k.into(), v.into());
        }
        t.env.insert("KIT_PROC_TOP".into(), std::process::id().to_string().into());
        // tests/run.sh exports it (herdr-ci.ps1 for tests/run.ps1): kit-rs's own calls back to unix/kit (kit task goal, task done…)
        // find this kit-rs (unix/kit's rs_ok). run.sh's KIT_RS_CHECK, KIT_RS_AS_BASH, KIT_RS_LOG are a few old sections' only
        t.env.insert("KIT_RS".into(), kit_rs.into());
        if !cfg!(windows) {
            // unix/kit hands kit-rs these
            let u = t.repo.join("unix");
            t.env.insert("KIT_RS_SH".into(), u.join("kit").into());
            t.env.insert("KIT_RS_LIB".into(), u.clone().into());
            t.env.insert("KIT_LIB".into(), u.into());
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
    /// the team source (kit init's argument)
    pub fn team(&self) -> String {
        self.dir.join("team").to_string_lossy().into_owned()
    }
    /// the kit-rs this run tests
    pub fn kit_rs(&self) -> PathBuf {
        self.kit_rs.clone()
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
        self.home = h;
    }
    pub fn env(&mut self, name: &str, val: impl AsRef<OsStr>) {
        self.env.insert(name.into(), val.as_ref().into());
    }
    pub fn unenv(&mut self, name: &str) {
        self.env.remove(OsStr::new(name));
    }

    /// write TEXT to PATH (its folders made)
    pub fn w(&self, p: &Path, text: impl AsRef<[u8]>) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(p, text).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    }
    /// PATH's text ("" when there is none)
    pub fn read(&self, path: &Path) -> String {
        std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }

    /// a step: NAME passed when OK; failed: "FAIL: NAME" and VALS (each cut to 400 bytes, the whole of a longer one in a file
    /// kept after the run, its path said)
    pub fn check(&self, name: &str, ok: bool, vals: &[&dyn Val]) {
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
        self.say(&format!("FAIL: {l}"));
    }

    /// kit ARGS: kit-rs, with the environment its launcher gives it, in the section's folder. It said 3 (bash or kit.ps1 would
    /// do it): a failure of its own
    pub fn kit(&self, args: &[&str]) -> Out {
        self.kit_with(None, None, true, args)
    }
    /// kit ARGS's stdout alone (2>/dev/null: what programs read)
    pub fn kit_out(&self, args: &[&str]) -> Out {
        self.kit_with(None, None, false, args)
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
        let o = match c.spawn() {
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
        .unwrap_or_else(|e| Out2 { rc: -1, out: String::new(), err: format!("(not started: {e})") });
        if o.rc == 3 {
            self.fail_one(&format!("kit-rs said 3 (left it to bash or kit.ps1): kit {}", args.join(" ")));
        }
        o
    }
    /// kit ARGS with PATH only DIRS and the fake hc's folder (a program not found)
    pub fn kit_path(&self, dirs: &[&Path], args: &[&str]) -> Out {
        let p = std::env::join_paths(dirs.iter().map(|d| d.to_path_buf()).chain([self.bin()])).unwrap_or_default();
        self.kit_with(Some(p), None, true, args)
    }
    fn kit_with(&self, path: Option<OsString>, input: Option<&str>, err: bool, args: &[&str]) -> Out {
        let o = run(self.kit_cmd(path, args), input, err);
        if o.rc == 3 {
            self.fail_one(&format!("kit-rs said 3 (left it to bash or kit.ps1): kit {}", args.join(" ")));
        }
        o
    }
    fn kit_cmd(&self, path: Option<OsString>, args: &[&str]) -> Command {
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
    /// PROG ARGS in the section's environment and folder (2>&1)
    pub fn run(&self, prog: &str, args: &[&str]) -> Out {
        let mut c = self.cmd(Path::new(prog));
        c.args(args);
        run(c, None, true)
    }
    fn cmd(&self, prog: &Path) -> Command {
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
        if cfg!(windows) {
            self.w(&fh.join("fake.ps1"), FAKE_HC_PS1);
            let ps = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
            self.w(&fh.join("bin/hc.cmd"), format!("@set HC_RAW=%*\r\n@\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{}\" %*\r\n", ps.display(), fh.join("fake.ps1").display()));
        } else {
            self.w(&fh.join("bin/hc"), FAKE_HC_SH.replace("@LOG@", &fh.join("log").to_string_lossy()));
            chmod(&fh.join("bin/hc"), 0o755);
        }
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
        if cfg!(windows) {
            self.w(&fh.join("fake.ps1"), "[IO.File]::AppendAllText((Join-Path $env:FH 'log'), ((@($args) | ForEach-Object { [string]$_ }) -join '|') + \"`n\", (New-Object Text.UTF8Encoding $false)); if ($env:FHRC) { [Console]::Error.WriteLine('no route'); exit [int]$env:FHRC }; $i = [array]::IndexOf(@($args), '--'); [Console]::Out.WriteLine('there: ' + ((@($args)[($i + 2)..($args.Count - 1)]) -join ' ')); exit 0\n");
            let ps = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32/WindowsPowerShell/v1.0/powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
            self.w(&fh.join("bin/hc.cmd"), format!("@\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{}\" %*\r\n", ps.display(), fh.join("fake.ps1").display()));
        } else {
            self.w(
                &fh.join("bin/hc"),
                "#!/bin/sh\n( IFS='|'; printf '%s\\n' \"$*\" ) >> \"$FH/log\"\n[ -z \"${FHRC:-}\" ] || { echo 'no route' >&2; exit \"$FHRC\"; }\nk=1 i=0; for a; do i=$((i + 1)); [ \"$a\" = -- ] && { k=$((i + 1)); break; }; done\nshift $k 2>/dev/null || set --; echo \"there: $*\"\n",
            );
            chmod(&fh.join("bin/hc"), 0o755);
        }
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
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// C run: its stdout, and stderr into the same pipe (2>&1) when ERR, else thrown away; INPUT its stdin (none: nothing)
fn run(mut c: Command, input: Option<&str>, err: bool) -> Out {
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
    let mut b = Vec::new();
    let _ = r.read_to_end(&mut b);
    let rc = ch.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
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

// shortcut: the fake hc is a script (sh; Windows a .cmd starting PowerShell), not the runner's exe as a fake (fake.rs, design 3);
// upgrade when the task sections' time on Windows matters
// task_setup's fake hc (lib.sh's): --help says --ttl, ls its ls.json, the rest logged ("HH:MM " out) and {"queued":true}
const FAKE_HC_SH: &str = r#"#!/bin/sh
case "$*" in *--help) echo "--ttl"; exit 0;; esac
case $1 in ls) cat "$(dirname "$0")/../ls.json" 2>/dev/null || echo {}; exit;; esac
printf "%s\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> '@LOG@'
echo '{"queued":true}'
"#;
// lib.ps1's (and ls, as lib.sh's): hc.cmd hands it its line as it got it (HC_RAW), split as an exe's C runtime splits it (the real hc is hc.exe)
const FAKE_HC_PS1: &str = r#"$a = $args
if ($env:HC_RAW) { $a = @(); $s = $env:HC_RAW; $cur = $null; $q = $false; $i = 0
    while ($i -lt $s.Length) { $c = $s[$i]
        if ($c -eq '\') { $n = 0; while ($i -lt $s.Length -and $s[$i] -eq '\') { $n++; $i++ }
            if ($i -lt $s.Length -and $s[$i] -eq '"') { $cur = "$cur" + ('\' * [Math]::Floor($n / 2)); if ($n % 2) { $cur += '"'; $i++ } } else { $cur = "$cur" + ('\' * $n) }; continue }
        if ($c -eq '"') { if ($q -and $i + 1 -lt $s.Length -and $s[$i + 1] -eq '"') { $cur = "$cur" + '"'; $i += 2; continue }; $q = -not $q; $cur = "$cur"; $i++; continue }
        if (-not $q -and ($c -eq ' ' -or $c -eq "`t")) { if ($null -ne $cur) { $a += $cur; $cur = $null }; $i++; continue }
        $cur = "$cur" + $c; $i++ }
    if ($null -ne $cur) { $a += $cur } }
if ($a -contains '--help') { [Console]::Out.WriteLine('--ttl'); exit 0 }
if ($a.Count -gt 0 -and $a[0] -ceq 'ls') { $f = Join-Path $env:FH 'ls.json'; if (Test-Path -LiteralPath $f) { [Console]::Out.Write([IO.File]::ReadAllText($f)) } else { [Console]::Out.WriteLine('{}') }; exit 0 }
[IO.File]::AppendAllText((Join-Path $env:FH 'log'), [regex]::new(' [0-2][0-9]:[0-5][0-9] ').Replace(($a -join ' '), ' ', 1) + "`n")
[Console]::Out.WriteLine('{"queued":true}'); exit 0
"#;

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
