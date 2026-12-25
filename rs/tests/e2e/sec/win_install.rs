//! windows/install.ps1 and kit self-update on Windows (tests/ps/install.ps1; #291, #368): what is installed and its kit.cmd, Git
//! Bash's kit, kit-rs.exe checked before anything of kit is changed, self-update by the install.ps1 of the version gone to. All in
//! the section's folder but one thing: install.ps1 adds its folder to this account's PATH in the registry, put back as it was at
//! the end. One of these at a time on a machine (two CI runs side by side, #314): a lock file in the real Temp.
use crate::ctx::Ctx;

#[cfg(not(windows))]
pub fn run(t: &mut Ctx) {
    t.skip("Windows only");
}

#[cfg(windows)]
pub fn run(t: &mut Ctx) {
    win::run(t)
}

#[cfg(windows)]
mod win {
    use crate::ctx::{json, Ctx, Out};
    use std::path::{Path, PathBuf};

    fn s(p: &Path) -> String {
        p.display().to_string()
    }
    /// powershell.exe on its own (this account's environment, not the section's)
    fn ps(script: &str) -> bool {
        std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).status().is_ok_and(|s| s.success())
    }

    /// this account's PATH in the registry, put back (its kind too) when this goes, however the section ends; the lock held till then
    struct UserPath {
        file: PathBuf,
        _lock: Held,
    }
    extern "system" {
        fn CreateMutexW(attr: *const u8, owner: i32, name: *const u16) -> isize;
        fn WaitForSingleObject(h: isize, ms: u32) -> u32;
        fn ReleaseMutex(h: isize) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    /// the machine's one lock on this account's PATH: a named mutex, not a file: CI's two slots each get their own TEMP and
    /// LOCALAPPDATA (kit-tmp, kit-tmp.2), so a file there was two locks and the PATH of one run was written over by the other
    struct Held(isize);
    impl Held {
        fn take() -> Option<Held> {
            let name: Vec<u16> = "Global\\kit-test-userpath".encode_utf16().chain([0]).collect();
            let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
            if h == 0 {
                return None;
            }
            // 0: ours; 0x80: the run that had it ended without letting go, ours now
            match unsafe { WaitForSingleObject(h, 600_000) } {
                0 | 0x80 => Some(Held(h)),
                _ => {
                    unsafe { CloseHandle(h) };
                    None
                }
            }
        }
    }
    impl Drop for Held {
        fn drop(&mut self) {
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
    const KEY: &str = "$ErrorActionPreference='Stop'; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true); $n=[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames";
    impl UserPath {
        fn keep(dir: &Path) -> Option<UserPath> {
            let lock = Held::take()?;
            let file = dir.join("user-path.txt");
            // (#822: 8 of them on win-build's build account) an earlier run killed before it put the PATH back left its folders
            // there: not kept, when they are gone from the disk
            let ok = ps(&format!("{KEY}; $v=$k.GetValue('Path',$null,$n); if ($null -ne $v) {{ $v=($v.Split(';') | Where-Object {{ $_ -notmatch '[\\\\/]kit-e2e\\.win-install\\.' -or (Test-Path -LiteralPath $_) }}) -join ';' }}; [IO.File]::WriteAllText('{}', $(if ($null -eq $v) {{ '-' }} else {{ \"$($k.GetValueKind('Path'))`n$v\" }}))", file.display()));
            ok.then_some(UserPath { file, _lock: lock })
        }
    }
    impl Drop for UserPath {
        fn drop(&mut self) {
            let f = self.file.display();
            if !ps(&format!("{KEY}; $w=[IO.File]::ReadAllText('{f}'); if ($w -ceq '-') {{ $k.DeleteValue('Path',$false) }} else {{ $i=$w.IndexOf(\"`n\"); $k.SetValue('Path',$w.Substring($i+1),[Microsoft.Win32.RegistryValueKind]$w.Substring(0,$i)) }}")) {
                eprintln!("win-install: the user PATH was not put back: {f}");
            }
        }
    }

    /// install.ps1 of SCRIPT's clone to HOME (AGENTKIT_HOME)
    fn install(t: &mut Ctx, home: &Path, script: &Path, args: &[&str]) -> Out {
        t.env("AGENTKIT_HOME", home);
        let f = s(script);
        let o = t.run("powershell", &[&["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &f], args].concat());
        t.unenv("AGENTKIT_HOME");
        o
    }
    /// kit-rs.exe ARGS as the kit.cmd installed in HOME runs it
    fn kit_at(t: &mut Ctx, home: &Path, args: &[&str]) -> Out {
        t.env("KIT_RS_PS1", home.join("lib").join("kit.ps1"));
        t.kit(args)
    }
    /// kit-rs.exe, the one tested, saying it is of commit C
    fn exe_of(t: &Ctx, c: &str) -> Vec<u8> {
        let (mut b, own) = (std::fs::read(t.kit_rs()).unwrap(), t.kit(&["--commit"]).text().trim().to_string());
        assert_eq!((own.len(), c.len()), (40, 40), "{own} {c}");
        let mut i = 0;
        while let Some(n) = b[i..].windows(40).position(|w| w == own.as_bytes()) {
            b[i + n..i + n + 40].copy_from_slice(c.as_bytes());
            i += n + 40;
        }
        b
    }
    fn no_new(lib: &Path) -> bool {
        !std::fs::read_dir(lib).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("kit-rs.new"))
    }
    fn tight(o: &Out) -> String {
        o.text().split_whitespace().collect()
    }

    /// upstream (up), a clone of it (dev), kit installed from that clone (inst3)
    struct Up {
        up: PathBuf,
        dev: PathBuf,
        inst: PathBuf,
        n: u32,
    }
    impl Up {
        fn head(&self, t: &Ctx) -> String {
            t.git(&self.up, &["rev-parse", "HEAD"])
        }
        /// upstream one commit on, ~/src/kit-rs.git's kit-rs of it EXE (None: one that says this commit), its SHA256SUMS SUM ("": the
        /// real one); then kit self-update
        fn next(&mut self, t: &mut Ctx, exe: Option<&[u8]>, sum: &str) -> Out {
            self.built(t, exe, sum);
            self.update(t)
        }
        /// (next's, no self-update)
        fn built(&mut self, t: &mut Ctx, exe: Option<&[u8]>, sum: &str) {
            self.n += 1;
            t.w(&self.up.join("VERSION"), format!("0.1.{}\n", self.n));
            t.git_commit(&self.up, "vx");
            let (c, w, g) = (self.head(t), t.dir().join(format!("kw{}", self.n)), t.home().join("src").join("kit-rs.git"));
            let b = exe.map_or_else(|| exe_of(t, &c), <[u8]>::to_vec);
            let real: String = kit_rs::sha::sha256(&b).iter().map(|b| format!("{b:02x}")).collect();
            t.w(&w.join("COMMIT"), format!("{c}\n"));
            t.w(&w.join("kit-rs-windows-x86_64"), &b);
            t.w(&w.join("SHA256SUMS"), format!("{}  kit-rs-windows-x86_64\n", if sum.is_empty() { &real } else { sum }));
            let _ = std::fs::remove_dir_all(&g);
            let (gd, wt) = (format!("--git-dir={}", s(&g)), format!("--work-tree={}", s(&w)));
            t.git(&self.up, &["init", "-q", "--bare", &s(&g)]);
            t.git(&w, &[&gd, &wt, "-c", "core.autocrlf=false", "add", "-A"]);
            t.git(&w, &[&gd, &wt, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "built"]);
            t.git(&w, &[&gd, "branch", "-f", "kit-rs", "HEAD"]);
        }
        fn update(&self, t: &mut Ctx) -> Out {
            t.env("AGENTKIT_HOME", &self.inst);
            let o = kit_at(t, &self.inst, &["self-update"]);
            t.unenv("AGENTKIT_HOME");
            o
        }
        /// install.ps1 run by hand (no -Quiet) at commit C: what it said, .rev before and after
        fn by_hand(&self, t: &mut Ctx, c: &str) -> (Out, bool) {
            let rev = self.inst.join("lib").join(".rev");
            let b = t.read(&rev);
            let o = install(t, &self.inst, &self.dev.join("windows").join("install.ps1"), &["-Rev", c]);
            let same = t.read(&rev) == b;
            (o, same)
        }
    }

    pub fn run(t: &mut Ctx) {
        let Some(_path) = UserPath::keep(&t.dir()) else {
            return t.check("this account's PATH kept, to be put back (its lock had within 10 minutes)", false, &[]);
        };
        // (kit.cmd and Git Bash's kit: the kit-rs.exe installed, not the runner's)
        t.unenv("KIT_RS");
        let (d, repo, team) = (t.dir(), t.repo(), t.team());
        let script = repo.join("windows").join("install.ps1");
        let tmpl = t.read(&repo.join("templates/gitea-kit-check.yaml")).replace('\r', "");
        let tmpl = tmpl.trim_end_matches('\n');
        let exe = std::fs::read(t.kit_rs()).unwrap();

        // ---------- install.ps1 ----------
        let inst = d.join("inst");
        let (lib, kit_cmd) = (inst.join("lib"), inst.join("kit.cmd"));
        let ix = lib.join("kit-rs.exe");
        let o0 = install(t, &inst, &script, &["-Quiet"]);
        t.w(&ix, &exe); // (what kit self-update puts there next)
        let o = t.run(&s(&kit_cmd), &["ci-template"]);
        t.check("installed kit has the ci template", o.rc == 0 && o.text() == tmpl, &[&o0, &o]);
        t.check("install.ps1 puts its own copy in lib (what kit.cmd says to run when kit-rs.exe is gone)", !t.read(&script).is_empty() && t.read(&lib.join("install.ps1")) == t.read(&script), &[]);
        // Claude Code runs commands in Git Bash on Windows, which finds kit.exe by name but not kit.cmd
        let gb = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join("Git").join("bin").join("bash.exe");
        let gb = gb.exists().then(|| s(&gb));
        // Git Bash keeps one /tmp for all of this account's shells, the first one's TEMP: another run of these tests that ends takes that
        // folder with it, and bash says so before its answer
        let bash = |t: &mut Ctx, line: &str| {
            gb.as_ref().map(|b| t.run(b, &["-c", line, "_", &s(&inst)]).without("bash.exe: warning: could not find /tmp, please create!"))
        };
        match bash(t, "export PATH=$(cygpath -u $1):$PATH; kit ci-template") {
            Some(o) => t.check("installed kit runs by name from Git Bash", o.rc == 0 && o.text() == tmpl, &[&o]),
            None => t.say("skip: no Git Bash here"),
        }
        // (#822) who ran it, from a shell in a shell whose Windows parent is gone: Claude's `eval '…' && pwd`. claude.exe: cmd by
        // that name
        if let Some(b) = &gb {
            let (cl, sc) = (t.dir().join("claude.exe"), t.dir().join("gb-note.cmd"));
            let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32").join("cmd.exe");
            let _ = std::fs::copy(cmd, &cl);
            t.w(&sc, format!("@\"{b}\" -c \"export PATH=$(cygpath -u '{}'):$PATH; eval 'kit note from-git-bash' && pwd\"\r\n@call \"{}\" note --pid {} --json\r\n", s(&inst), s(&inst.join("kit.cmd")), std::process::id()));
            let o = t.run(&s(&cl), &["/c", &s(&sc)]);
            t.check("installed kit in Git Bash, as Claude runs it: kit note finds the claude above (#822)", o.rc == 0 && o.has("進度記下了"), &[&o]);
            // Herdr's header asks for the pane's process (the cmd.exe of kit.cmd), above the claude that wrote it: here the test's own
            t.check("kit note --pid of a process above the claude: the note of the claude under it (#822)", o.has("\"text\": \"from-git-bash\""), &[&o]);
        }

        // Claude's status line and hooks: the installed kit.cmd, its path with / and not quoted, so that Claude runs it in Git Bash and
        // in PowerShell (Windows without Git Bash) alike, what Claude hands over on stdin read
        t.set_home("homei");
        let o0 = kit_at(t, &inst, &["init", &team]);
        let st = t.read(&t.home().join(".claude/settings.json"));
        let (sl, kcm) = (json(&st, "statusLine.command"), s(&kit_cmd).replace('\\', "/"));
        let sli = d.join("sli.json");
        t.w(&sli, r#"{"model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"cache_creation_input_tokens":1146,"cache_read_input_tokens":138452},"used_percentage":34.9}}"#);
        let want = "Opus 5.5 · context 35%（139k / 400k）";
        let plain = kcm.bytes().all(|c| c.is_ascii_alphanumeric() || b":/._-".contains(&c)); // (other characters: powershell -File "…")
        let u8out = "[Console]::OutputEncoding=[Text.Encoding]::UTF8";
        let o1 = t.run("powershell", &["-NoProfile", "-Command", &format!("{u8out}; Get-Content -Raw '{}' | powershell -NoProfile -Command '{}'", s(&sli), sl.replace('\'', "''"))]);
        t.check(
            "statusLine: the installed kit.cmd, not quoted (else powershell -File); PowerShell runs it, stdin read",
            (if plain { sl == format!("{kcm} statusline") } else { sl.starts_with("powershell ") }) && o1.text().trim() == want,
            &[&o0, &sl, &o1],
        );
        if let Some(o2) = bash(t, &format!("{sl} < '{}'", s(&sli).replace('\\', "/"))) {
            t.check("statusLine: Git Bash runs it too, stdin read", o2.text().trim() == want, &[&o2]);
        }
        if plain {
            t.check("hooks: Claude's run the installed kit.cmd too", st.contains(&format!("\"{kcm} handoff-hook")), &[&st]);
        }
        t.set_home("home");
        // (#1225) run while kit self-update puts kit-rs.exe in (its .rev there first): waited for, not "gone"
        let back = |after: u64| {
            let (ix, exe, tmp) = (ix.clone(), exe.clone(), ix.with_extension("new"));
            std::fs::remove_file(&ix).unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(after));
                std::fs::write(&tmp, &exe).unwrap();
                std::fs::rename(&tmp, &ix).unwrap();
            })
        };
        let h = back(1200);
        let o = t.run(&s(&kit_cmd), &["ci-template"]);
        h.join().unwrap();
        t.check("kit.cmd run while kit-rs.exe is being replaced: waits for it and runs it", o.rc == 0 && o.text() == tmpl, &[&o]);
        let h = back(1200);
        let o = bash(t, "export PATH=$(cygpath -u $1):$PATH; kit ci-template");
        h.join().unwrap();
        if let Some(o) = o {
            t.check("Git Bash's kit run while kit-rs.exe is being replaced: the same", o.rc == 0 && o.text() == tmpl, &[&o]);
        }
        t.env("KIT_RS_WAIT", "0"); // (gone for good from here on: not waited for each time)
        // none there: kit.cmd and Git Bash's kit say how to put it back, exit 1
        std::fs::remove_file(&ix).unwrap();
        let o3 = t.run(&s(&kit_cmd), &["version"]);
        t.check("kit.cmd without kit-rs.exe: says to run install.ps1 again, exit 1", o3.rc == 1 && o3.has("少了這一版的 kit-rs.exe") && o3.has(&s(&lib.join("install.ps1"))) && o3.has(" -Rev "), &[&o3]);
        if let Some(o4) = bash(t, "export PATH=$(cygpath -u $1):$PATH; kit version") {
            t.check("Git Bash's kit without kit-rs.exe: the same, exit 1", o4.rc == 1 && o4.has("少了這一版的 kit-rs.exe") && o4.has("lib\\install.ps1") && o4.has(" -Rev "), &[&o4]);
        }
        // (as unix/kit) git's commit-msg check: the commit let through, kept in unchecked-commits.tsv for kit task stopcheck (Git Bash's kit)
        let (msg, kc) = (d.join("cmsg"), t.home().join(".config/agentkit"));
        t.w(&msg, "x\n\nTask: 1\n");
        let o6 = t.run(&s(&kit_cmd), &["task", "check-commit", &s(&msg)]);
        t.check("kit.cmd without kit-rs.exe: a commit let through", o6.rc == 0 && o6.has("commit 放行"), &[&o6]);
        if let Some(o5) = bash(t, &format!("export PATH=$(cygpath -u $1):$PATH; kit task check-commit '{}'", s(&msg))) {
            let l = t.read(&kc.join("unchecked-commits.tsv"));
            t.check("Git Bash's kit without kit-rs.exe: a commit let through, kept to be checked", o5.rc == 0 && o5.has("commit 放行") && l.contains("\tx\t沒有這一版的 kit-rs.exe\t"), &[&o5, &l]);
        }
        // Codex's guard: refused where tools are limited (kit's list; the agent's, KIT_CODEX_DENY) or it is not known yet, else let through
        let (my, dl) = (kc.join("machine.yaml"), kc.join("ctx/required-deny.txt"));
        let mut bad = String::new();
        for (n, my_there, list, agent, deny) in [("kit not set up", false, None, false, false), ("no list yet", true, None, false, true), ("an empty list", true, Some(""), false, false), ("a limit", true, Some("Bash\n"), false, true), ("the agent's", false, None, true, true)] {
            let _ = std::fs::remove_file(&my);
            let _ = std::fs::remove_file(&dl);
            if my_there {
                t.w(&my, "");
            }
            if let Some(l) = list {
                t.w(&dl, l);
            }
            if agent {
                t.env("KIT_CODEX_DENY", "Bash");
            }
            let a = t.run(&s(&kit_cmd), &["codex-guard"]);
            let b = bash(t, "export PATH=$(cygpath -u $1):$PATH; kit codex-guard");
            t.unenv("KIT_CODEX_DENY");
            for o in [Some(a), b].iter().flatten() {
                let said = json(o.text(), "hookSpecificOutput.permissionDecision") == "deny" && json(o.text(), "hookSpecificOutput.permissionDecisionReason").contains("kit version");
                if o.rc != 0 || said != deny || !deny && !o.text().is_empty() {
                    bad += &format!(" [{n}] {} {}", o.rc, o.text());
                }
            }
        }
        let _ = std::fs::remove_file(&my);
        let _ = std::fs::remove_file(&dl);
        t.check("kit.cmd, Git Bash's kit without kit-rs.exe: codex-guard refuses only where tools are limited, or it is not known yet", bad.is_empty(), &[&bad]);
        let o = t.run(&s(&kit_cmd), &["statusline"]);
        t.check("kit.cmd without kit-rs.exe: the status line says it, exit 0", o.rc == 0 && o.text().starts_with("kit：少了這一版的 kit-rs.exe"), &[&o]);
        t.w(&ix, &exe);

        // kit 0.2 kept panel files in its own lib: a new install takes them out; a panel installed in a screen program stays
        let (old_ps1, ha) = (lib.join("kit.ps1"), d.join("herdr-app"));
        t.w(&lib.join("herdr/kit-panel/main.js"), "old");
        t.w(&old_ps1, "old");
        t.w(&ha.join("mods/kit/main.js"), "old");
        t.w(&ha.join("mods/kit/.kit-panel"), "");
        t.env("HERDR_APP_HOME", &ha);
        let o = install(t, &inst, &script, &["-Quiet"]);
        t.unenv("HERDR_APP_HOME");
        t.check("reinstall removes the panel files kit 0.2 left in its own folder", o.rc == 0 && !lib.join("herdr").exists(), &[&o]);
        t.check("reinstall leaves an old kit.ps1 (hooks may still name it) and places none", t.read(&old_ps1) == "old", &[&o]);
        // the next kit sync rewrites the hooks (kit.cmd) and takes it away
        t.set_home("homek");
        let o = kit_at(t, &inst, &["init", &team]);
        let st = t.read(&t.home().join(".claude/settings.json"));
        t.set_home("home");
        t.check("kit sync (init) on Windows: lib\\kit.ps1 an older kit left is taken away once the hooks run kit.cmd", o.rc == 0 && !old_ps1.exists() && st.contains("kit.cmd"), &[&o, &st]);
        t.check("reinstall leaves a panel installed in a screen program alone", t.read(&ha.join("mods/kit/main.js")) == "old" && ha.join("mods/kit/.kit-panel").exists(), &[]);

        // a clone with uncommitted edits (an agent working in it): install.ps1 installs what is committed
        let (dirty, inst2, f) = (d.join("dirty"), d.join("inst2"), "templates/gitea-kit-check.yaml");
        t.git(&d, &["clone", "-q", &s(&repo), &s(&dirty)]);
        let x = t.read(&dirty.join(f)) + "\n# half-done edit\n";
        t.w(&dirty.join(f), x);
        let o = install(t, &inst2, &dirty.join("windows").join("install.ps1"), &["-Quiet"]);
        let y = t.read(&inst2.join("lib").join(f));
        t.check("install.ps1 in a clone with uncommitted edits installs what is committed", !y.is_empty() && !y.contains("half-done edit") && t.read(&dirty.join(f)).contains("half-done edit"), &[&o]);

        // ---------- kit self-update: what the clone's upstream has, not its HEAD (commits CI has not passed); the clone untouched ----------
        let mut u = Up { up: d.join("up"), dev: d.join("dev"), inst: d.join("inst3"), n: 1 };
        std::fs::create_dir_all(&u.up).unwrap();
        let tar = s(&d.join("up.tar"));
        t.git(&repo, &["archive", "-o", &tar, "HEAD", "windows", "templates", "tools", "VERSION"]);
        t.run("tar", &["-x", "-f", &tar, "-C", &s(&u.up)]);
        t.git(&u.up, &["init", "-q"]);
        t.git_commit(&u.up, "v1");
        t.git(&d, &["clone", "-q", &s(&u.up), &s(&u.dev)]);
        let dev_script = u.dev.join("windows").join("install.ps1");
        let o0 = install(t, &u.inst, &dev_script, &["-Quiet"]);
        t.w(&u.up.join("VERSION"), "0.1.1\n");
        t.git_commit(&u.up, "v2");
        t.w(&u.dev.join("VERSION"), "9.9.9\n");
        t.git_commit(&u.dev, "not pushed yet");
        t.w(&dev_script, "exit 1\n"); // (the clone's own script, older than the version gone to: not the one run)
        let (v1, up) = (t.git(&u.dev, &["rev-parse", "HEAD"]), t.git(&u.dev, &["rev-parse", "--abbrev-ref", "@{u}"]));
        let o = u.update(t);
        let (l3, hc) = (u.inst.join("lib"), u.head(t));
        let x3 = l3.join("kit-rs.exe");
        t.check(
            "self-update installs upstream's commit, counts the clone's own, leaves the clone alone",
            t.read(&l3.join("VERSION")).trim() == "0.1.1"
                && o.has(&format!("已更新到 0.1.1（{}）", &hc[..12]))
                && o.has(&format!("     裝的是 {up} 那一版；本機 clone 比它多 1 個 commit 沒裝"))
                && t.git(&u.dev, &["rev-parse", "HEAD"]) == v1
                && t.read(&l3.join(".rev")).trim() == hc,
            &[&o0, &o],
        );
        // its kit-rs.exe: only ~/src/kit-rs.git's of this commit, its sha256 the record's (here SHA256SUMS: no approvals) and it saying
        // that commit itself; else none, and why
        t.check("self-update: no ~/src/kit-rs.git: no kit-rs.exe, why said", !x3.exists() && o.has("kit：沒放 kit-rs（這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過））：kit 沒有它不能用"), &[&o]);
        let says = |t: &Ctx, p: &Path| t.run(&s(p), &["--commit"]).text().trim().to_string();
        let r0 = u.next(t, None, "");
        let (c0, s0) = (u.head(t), says(t, &x3));
        let r1 = u.next(t, None, "");
        let (c1, s1) = (u.head(t), says(t, &x3));
        t.check(
            "self-update: a kit-rs.exe of that commit is put in, over an older one too",
            r0.has("kit：kit-rs 放好了（kit-rs-windows-x86_64，sha256 對過SHA256SUMS）") && s0 == c0 && s1 == c1 && c0 != c1,
            &[&r0, &s0, &c0, &r1, &s1, &c1],
        );
        // (#422) every self-update's end in <conf>\state\self-update.json; the kit-rs.exe it replaced kept as kit-rs.prev.exe
        let rf = t.home().join(".config").join("agentkit").join("state").join("self-update.json");
        let j1 = t.read(&rf);
        let jv = |j: &str, k: &str| crate::ctx::json(j, k);
        t.check(
            "self-update's result file: ok, the commit asked for, installed and its kit-rs.exe's; the one before kept as kit-rs.prev.exe",
            r1.rc == 0 && jv(&j1, "result") == "ok" && jv(&j1, "want") == c1 && jv(&j1, "have") == c1 && jv(&j1, "kit_rs") == c1 && jv(&j1, "before") == c0 && says(t, &l3.join("kit-rs.prev.exe")) == c0,
            &[&r1, &j1],
        );
        t.git(&u.dev, &["checkout", "-q", "--", "windows/install.ps1"]);
        let x = t.kit2(&["--commit"]).out;
        t.check("kit-rs.exe --commit: 40 letters and LF, no CR (an older kit-rs.exe, updating to it, takes only the LF off)", x.len() == 41 && x.ends_with('\n') && x[..40].bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')), &[&x]);
        // a broken one: what kit.cmd says to run, run as it says, puts it back
        t.w(&x3, "broken\n");
        let o = t.run(&s(&u.inst.join("kit.cmd")), &["version"]);
        let line = o.text().split_once("跑  ").and_then(|x| x.1.split_once("  裝回來")).map_or("", |x| x.0);
        let cmd = d.join("said.cmd");
        t.w(&cmd, format!("@{line}\r\n"));
        t.env("AGENTKIT_HOME", &u.inst);
        let i0 = t.run(&s(&cmd), &[]);
        t.unenv("AGENTKIT_HOME");
        let o2 = t.run(&s(&u.inst.join("kit.cmd")), &["ci-template"]);
        t.check("kit.cmd with a broken kit-rs.exe: the line it says puts this version's back, its sha256 SHA256SUMS'; kit.cmd runs it", line.contains(&format!(" -Rev {c1}")) && i0.rc == 0 && i0.has("kit-rs 也放好了（sha256 對過SHA256SUMS）") && says(t, &x3) == c1 && o2.rc == 0 && o2.text() == tmpl && no_new(&l3), &[&o, &i0, &o2]);

        let no_exe = b"not an exe\n";
        let o1 = u.next(t, Some(no_exe), &"0".repeat(64));
        let h1 = u.head(t);
        let j2 = t.read(&rf);
        t.check(
            "self-update, its kit-rs.exe not placed: result failed, the commit asked for, kit's (the one before) and why",
            jv(&j2, "result") == "failed" && jv(&j2, "want") == h1 && jv(&j2, "have") == c1 && jv(&j2, "kit_rs") == c1 && jv(&j2, "why").contains("kit-rs 沒換成"),
            &[&o1, &j2],
        );
        let i1 = u.by_hand(t, &h1);
        let o2 = u.next(t, Some(no_exe), "");
        let hc = u.head(t);
        let (i2, i3, i4) = (u.by_hand(t, &hc), u.by_hand(t, &v1), u.by_hand(t, &hc));
        let old = says(t, &x3); // (the older kit-rs.exe stays, and kit's files are put back to its version: kit.cmd runs it, #422)
        let o = t.run(&s(&u.inst.join("kit.cmd")), &["version"]);
        t.check(
            "self-update: kit-rs whose sha256 is not SHA256SUMS', or that does not run: not placed, why said, exit 1; kit's files put back to the version before (its .rev), kit.cmd runs the older one",
            o.rc == 0 && t.read(&l3.join(".rev")).trim() == c1 && o1.rc == 1 && o2.rc == 1 && o1.has("：kit 換回原本的 ") && o2.has("：kit 換回原本的 ")
                && o1.has("kit：沒放 kit-rs（kit-rs-windows-x86_64 的 sha256 ")
                && o1.has(" 跟SHA256SUMS的 000000000000 不一樣）：kit 沒有它不能用")
                && o2.has("kit：沒放 kit-rs（kit-rs-windows-x86_64 在這台跑不起來，或說它不是這一版）：kit 沒有它不能用")
                && old == c1
                && no_new(&l3),
            &[&o1, &o2, &old, &o],
        );
        t.check(
            "install.ps1: kit-rs.exe whose sha256 is not SHA256SUMS', or that does not run: stopped, kit as it was",
            i1.0.rc == 1 && i1.1 && tight(&i1.0).contains("跟SHA256SUMS的不一樣") && i2.0.rc == 1 && i2.1 && old == c1 && no_new(&l3),
            &[&i1.0, &i2.0],
        );
        t.check(
            "install.ps1: no kit-rs.exe of this commit: stopped, kit as it was (#291: kit is kit-rs.exe only), which commit there is said",
            i3.0.rc == 1 && i3.1 && i3.0.has("kit 不能用") && i3.0.has(&format!("-Rev {hc}")) && i4.0.rc == 1 && i4.1,
            &[&i3.0, &i4.0],
        );
        // machine.yaml's approvals written another way (a BOM, a space before the colon, indented, quoted): never taken as none
        let ap = d.join("apcfg");
        t.env("AGENTKIT_CONFIG", &ap);
        let mut bad = String::new();
        for l in ["\u{feff}approvals: C:/none", "approvals : C:/none", "  approvals: C:/none", "\"approvals\": C:/none", "approvals:"] {
            t.w(&ap.join("machine.yaml"), format!("{l}\nsigners: C:/none\n"));
            let (o, same) = u.by_hand(t, &hc);
            let w = tight(&o);
            if o.rc != 1 || !same || !(w.contains("核准紀錄沒有這一版") || w.contains("讀不出值")) {
                bad += &format!(" [{l}] {} {}", o.rc, o.text());
            }
        }
        t.unenv("AGENTKIT_CONFIG");
        t.check("install.ps1: approvals written another way are not taken as none", bad.is_empty(), &[&bad]);

        // a kit-rs.exe cut off: kit.cmd looks at its size (install.ps1's kit-rs.size) and does not start it (cmd waited for ever on a box
        // nobody sees)
        let sz = t.read(&l3.join("kit-rs.size")).trim().to_string();
        t.w(&x3, &exe[..1000]);
        t.w(&l3.join("kit-rs.size"), format!("{} 5000\r\n", t.read(&l3.join(".rev")).trim()));
        let o = t.run_capped(60, &s(&u.inst.join("kit.cmd")), &["note", "--history"]);
        std::fs::remove_file(&x3).unwrap();
        // (the self-updates above went back to c1: its kit-rs.size, install.ps1's by hand, back too)
        t.check("install.ps1 writes kit-rs.size (commit, bytes); kit.cmd does not start a kit-rs.exe cut off, and ends", sz == format!("{c1} {}", exe.len()) && o.rc == 1, &[&sz, &o]);

        // two at once (four read, ran and took away each other's kit-rs.new.exe, 12/13): one waits for the other (kit's lock), each its
        // own kit-rs.new.PID.exe
        let o = u.next(t, Some(no_exe), "");
        let sz = t.read(&l3.join("kit-rs.size")).trim().to_string();
        t.check(
            "self-update with no kit-rs.exe there before (nothing whole to go back to): kit goes on to the new version as before, install.ps1 -Quiet's kit-rs.size too; exit 1",
            o.rc == 1 && sz == format!("{} {}", u.head(t), no_exe.len()) && t.read(&l3.join(".rev")).trim() == u.head(t) && o.has("kit-rs 沒換成（") && !o.has("換回原本的"),
            &[&o, &sz],
        );
        let two = d.join("two.ps1");
        t.w(&two, "param($x, $d)\n$p = foreach ($n in 1, 2) { $q = Start-Process -PassThru -NoNewWindow $x self-update -RedirectStandardOutput \"$d\\two$n.out\" -RedirectStandardError \"$d\\two$n.err\"; $null = $q.Handle; $q }\n$p | ForEach-Object { $_.WaitForExit(); \"rc $($_.ExitCode)\" }\n");
        t.env("AGENTKIT_HOME", &u.inst);
        let o = t.run_capped(180, "powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &s(&two), &s(&t.kit_rs()), &s(&d)]);
        t.unenv("AGENTKIT_HOME");
        let w = [1, 2].map(|n| t.read(&d.join(format!("two{n}.out"))) + &t.read(&d.join(format!("two{n}.err"))));
        let cf = t.home().join(".config/agentkit");
        t.check(
            "self-update twice at once: each said why kit-rs is not placed (the file it ran was its own), none read away by the other; no kit-rs.new*, no sync.lock left",
            o.text() == "rc 1\nrc 1"
                && w.iter().all(|w| w.contains("kit：沒放 kit-rs（kit-rs-windows-x86_64 在這台跑不起來，或說它不是這一版）") && !w.contains("讀不了") && !w.contains("沒有這個檔"))
                && no_new(&l3)
                && !cf.join("sync.lock").exists()
                && !cf.join("sync.lock.rs").exists(),
            &[&o, &w[0], &w[1]],
        );
        // (#830) one that runs as kit-rs.new.*.exe but not in its place (antivirus; here a manifest only kit-rs.exe's name has)
        let r = u.next(t, None, "");
        let (c5, b5) = (says(t, &x3), std::fs::read(&x3).unwrap());
        let h5 = u.head(t);
        u.built(t, None, "");
        let c6 = u.head(t);
        t.git(&u.dev, &["fetch", "-q"]);
        let mf = l3.join("kit-rs.exe.manifest");
        t.w(&mf, "not a manifest");
        let i6 = u.by_hand(t, &c6);
        std::fs::remove_file(&mf).unwrap();
        let back = std::fs::read(&x3).unwrap() == b5;
        let i7 = u.by_hand(t, &c6);
        t.check(
            "install.ps1: a new kit-rs.exe that does not run in its place: the one before back, kit as it was; one that runs: installed",
            c5 == h5 && i6.0.rc == 1 && i6.1 && tight(&i6.0).contains("換回原本的") && back && no_new(&l3) && i7.0.rc == 0 && !i7.1 && says(t, &x3) == c6,
            &[&r, &i6.0, &i7.0],
        );
        let now = t.run("powershell", &["-NoProfile", "-Command", &format!("{u8out}; {KEY}; $k.GetValue('Path','',$n)")]);
        t.check("install.ps1 adds its folder to the user PATH", now.text().split(';').any(|p| p == s(&inst)), &[&now]);
    }
}
