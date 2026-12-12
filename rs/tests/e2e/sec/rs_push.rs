//! kit push's sending in kit-rs (tests/sh/rs-push.sh; #291, rs/src/push_send.rs) against what bash's cmd_push did, kept in
//! tests/gold/rs-push (lib.sh's gold, #357; the day in a branch's name as @DAY@). Each case is set up from nothing (fixed commit
//! dates: the same commits), then kit push run once with kit-rs (through unix/kit, KIT_RS=kit-rs): its stdout, stderr and exit
//! code, its progress file (times and pid taken out), the refs and status of the work repo and of its remotes, the lock, the
//! temp folders, and what the fake curl was asked (its arguments, the header's and the body's bytes) compared.
use crate::ctx::Ctx;
use std::cell::Cell;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

// a fake curl: what it is asked, a line each (the temp folder's name taken out), the files it reads (-H @, --data-binary @)
const CURL: &str = r#"#!/bin/sh
for a; do printf 'arg %s\n' "$a"; done | sed -E 's#/kit-push\.[^/]*/#/TMP/#' >> "$FAKE_LOG"
o=""; prev=""
for a; do
    case $prev in
        -o) o=$a;;
        -H|--data-binary) case $a in @*) f=${a#@}; printf '== %s (%s)\n' "${f##*/}" "$(ls -l "$f" | cut -c1-10)" >> "$FAKE_LOG"; cat "$f" >> "$FAKE_LOG"; echo >> "$FAKE_LOG"
                              printf '== the folder (%s)\n' "$(ls -ld "${f%/*}" | cut -c1-10)" >> "$FAKE_LOG";; esac;;
    esac; prev=$a
done
# FAKE_KILL: Ctrl-C while curl runs (the kit above it gets INT: bash, or kit-rs and the bash that waits for it)
if [ -n "${FAKE_KILL:-}" ]; then p=$PPID; while [ -n "$p" ] && [ "$p" -gt 1 ]; do
    case $(ps -o args= -p "$p") in *kit-rs*|*unix/kit*) kill -INT "$p";; *) break;; esac; p=$(ps -o ppid= -p "$p" | tr -d ' '); done; fi   # (up to the first one not kit's: the test's own shell; a shell further up with kit-rs in its words is not ours to stop)
[ -z "$o" ] || [ "${FAKE_CODE:-201}" = 000 ] || printf '%s' "${FAKE_BODY:-{\"number\": 1, \"html_url\": \"http://gitea.example/acme/team/pulls/1\"}}" > "$o"
printf '%s' "${FAKE_CODE:-201}"
"#;

struct U<'a> {
    c: &'a Ctx,
    t: PathBuf,
    p: PathBuf,
    w: PathBuf,
    o: PathBuf,
    cf: PathBuf,
    day: String,
    /// direct's second remote, listed from then on in every state (bash's EXTRA_REPOS, never unset)
    extra: Cell<bool>,
}

type Setup = fn(&U);

impl U<'_> {
    fn git(&self, d: &Path, a: &[&str]) -> String {
        let ds = s(d);
        let mut v = vec!["-C", ds.as_str()];
        v.extend(a);
        self.c.run("git", &v).text().to_string()
    }
    fn gw(&self, a: &[&str]) {
        self.git(&self.w, a);
    }
    fn ps(&self, x: &str) -> String {
        s(&self.p.join(x))
    }
    fn add(&self, f: &Path, t: &str) {
        self.c.w(f, self.c.read(f) + t);
    }
    fn script(&self, f: &Path, t: &str) {
        self.c.w(f, t);
        chmod(f, 0o755);
    }
    /// the work repo W, its origin O (a bare repo, acme/team), the config folder C
    fn base(&self) {
        let (c, w, o) = (self.c, s(&self.w), s(&self.o));
        for d in [self.p.join("remote/acme"), self.cf.clone(), self.p.join("tmp")] {
            let _ = std::fs::create_dir_all(d);
        }
        c.w(&self.cf.join("private-words.txt"), "# mine\nTopSecretName\n");
        c.run("git", &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &o]);
        c.run("git", &["-c", "init.defaultBranch=main", "init", "-q", &w]);
        c.w(&self.w.join("kit.yaml"), "name: team\nallowed_hosts: [gitea.example]\nauthor_domains: [corp.example]\n");
        c.w(&self.w.join("rules/base.md"), "Be kind.\n");
        self.gw(&["config", "user.name", "tester"]);
        self.gw(&["config", "user.email", "me@corp.example"]);
        self.gw(&["add", "-A"]);
        self.gw(&["commit", "-qm", "init"]);
        self.gw(&["remote", "add", "origin", &o]);
        self.gw(&["push", "-q", "origin", "main"]);
        self.gw(&["fetch", "-q", "origin"]);
        self.gw(&["remote", "set-head", "origin", "main"]);
    }
    fn skill(&self, n: &str) {
        self.c.w(&self.w.join(format!("skills/{n}/SKILL.md")), format!("---\nname: {n}\ndescription: p\n---\nok\n"));
    }
    /// what the run left
    fn state(&self, rc: i32) -> Vec<u8> {
        let (p, cf) = (&self.p, &self.cf);
        let mut o = format!("== rc {rc}\n== stdout\n").into_bytes();
        o.extend(bytes(&p.join("o")));
        o.extend(b"== stderr\n");
        o.extend(bytes(&p.join("e")));
        o.extend(b"== progress\n");
        let mut js: Vec<PathBuf> = std::fs::read_dir(cf.join("push")).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        js.sort();
        for f in js.iter().filter(|f| f.is_file() && f.to_string_lossy().ends_with(".json") && !f.file_name().unwrap().to_string_lossy().starts_with('.')) {
            o.extend(format!("{}\n", f.file_name().unwrap().to_string_lossy()).into_bytes());
            o.extend(times_out(&self.c.read(f)).into_bytes());
        }
        o.extend(format!("== lock {}\n", if cf.join("sync.lock").exists() { "there" } else { "" }).into_bytes());
        let tmp: Vec<String> = ls_a(&p.join("tmp")).into_iter().filter(|x| !x.starts_with('.')).collect();
        o.extend(format!("== tmp {}\n", tmp.iter().map(|x| format!("{x} ")).collect::<String>()).into_bytes());
        let mut gs = vec![self.w.clone(), self.o.clone()];
        if self.extra.get() {
            gs.push(p.join("two.git"));
        }
        for g in &gs {
            o.extend(format!("== {}\n", s(g)).into_bytes());
            let mut q: Vec<&[&str]> = vec![&["for-each-ref", "--format=%(refname) %(objectname)"]];
            if *g == self.w {
                q.push(&["symbolic-ref", "-q", "HEAD"]);
                q.push(&["status", "--porcelain"]);
            }
            for a in q {
                let t = self.git(g, a);
                if !t.is_empty() {
                    o.extend(format!("{t}\n").into_bytes());
                }
            }
        }
        o.extend(b"== curl\n");
        o.extend(bytes(&p.join("curl.log")));
        o
    }
    /// one case: set up from nothing, kit push ARGS by kit-rs (through unix/kit) in W (CD: there) with ENV more; its state.
    /// (run from a script of its own: no shell above kit has kit-rs or unix/kit in its words, the fake curl's INT stops at it)
    fn side(&self, setup: Setup, args: &[&str], env: &[&str], cd: Option<&Path>, path: &str) -> Vec<u8> {
        rm_rf(&self.p);
        let _ = std::fs::create_dir_all(&self.p);
        self.base();
        setup(self);
        let sq = |x: &str| format!("'{}'", x.replace('\'', "'\\''"));
        let mut e = vec![
            format!("PATH={}:{path}", s(&self.t.join("pbin"))),
            format!("AGENTKIT_CONFIG={}", s(&self.cf)),
            format!("TMPDIR={}", self.ps("tmp")),
            format!("FAKE_LOG={}", self.ps("curl.log")),
            format!("KIT_RS={}", s(&self.c.kit_rs())),
            format!("KIT_RS_LOG={}", s(&self.t.join("push.fall"))),
        ];
        e.extend(env.iter().map(|x| x.to_string()));
        let mut l = String::from("exec env");
        e.iter().for_each(|x| l += &format!(" {}", sq(x)));
        l += &format!(" {} push", sq(&s(&self.c.repo().join("unix/kit"))));
        args.iter().for_each(|x| l += &format!(" {}", sq(x)));
        let go = self.t.join("push-go.sh");
        self.c.w(&go, l + "\n");
        let rc = run_in(self.c, cd.unwrap_or(&self.w), &[], &["sh".into(), s(&go)], None, &self.p.join("o"), &self.p.join("e"));
        self.c.w(&self.p.join("rc"), format!("{rc}\n"));
        self.state(rc)
    }
}

/// sed -E 's/"(started|beat)": [0-9]+/"\1": T/g; s/"pid": [0-9]+/"pid": P/' (pid: the first on a line)
fn times_out(t: &str) -> String {
    let sub = |l: &str, k: &str, to: &str, all: bool| {
        let (mut o, mut rest) = (String::new(), l);
        while let Some(i) = rest.find(k) {
            let n = rest[i + k.len()..].bytes().take_while(|b| b.is_ascii_digit()).count();
            if n == 0 {
                o += &rest[..i + k.len()];
                rest = &rest[i + k.len()..];
                continue;
            }
            o += &rest[..i];
            o += to;
            rest = &rest[i + k.len() + n..];
            if !all {
                break;
            }
        }
        o + rest
    };
    t.split_inclusive('\n')
        .map(|l| {
            let l = sub(l, "\"started\": ", "\"started\": T", true);
            let l = sub(&l, "\"beat\": ", "\"beat\": T", true);
            sub(&l, "\"pid\": ", "\"pid\": P", false)
        })
        .collect()
}

fn none(_: &U) {}
fn other(u: &U) {
    u.c.w(&u.w.join("notes.txt"), "not an item\n");
}
fn dry(u: &U) {
    u.skill("pfoo");
    other(u);
    u.c.w(&u.w.join("skills/pfoo/__pycache__/x.pyc"), b"\0\x01");
}
fn secret(u: &U) {
    u.skill("pfoo");
    u.add(&u.w.join("skills/pfoo/SKILL.md"), "TopSecretName here\n");
}
fn author(u: &U) {
    u.skill("pfoo");
    u.gw(&["config", "user.email", "me@home.example"]);
}
fn host(u: &U) {
    u.skill("pfoo");
    u.gw(&["remote", "set-url", "origin", "https://public-git.example/acme/team.git"]);
}
fn send(u: &U) {
    u.c.w(&u.w.join("rules/base.md"), "Be kinder.\n");
    u.c.w(&u.w.join("rules/pnew.md"), "x\n");
    u.skill("pfoo");
    u.c.w(&u.w.join("skills/pfoo/notes.md"), "z\n");
    u.c.w(&u.w.join("notes.txt"), "local only\n");
    u.gw(&["add", "notes.txt"]);
    u.gw(&["commit", "-qm", "local only"]);
}
fn taken(u: &U) {
    send(u);
    let b = format!("kit/base-pnew-pfoo-{}", u.day);
    u.gw(&["branch", "-q", &b]);
    u.gw(&["push", "-q", "origin", &format!("main:refs/heads/{b}-2")]);
}
fn tokfile(u: &U) {
    send(u);
    u.c.w(&u.cf.join("gitea-token"), "file-tok-456\n");
    chmod(&u.cf.join("gitea-token"), 0o644);
}
fn tokfile6(u: &U) {
    tokfile(u);
    chmod(&u.cf.join("gitea-token"), 0o600);
}
fn insteadof(u: &U) {
    send(u);
    u.gw(&["remote", "set-url", "origin", "https://gitea.example/acme/team.git"]);
    u.gw(&["config", &format!("url.{}/remote/.insteadOf", s(&u.p)), "https://gitea.example/"]);
}
fn notown(u: &U) {
    insteadof(u);
    u.c.w(&u.w.join("kit.yaml"), "name: team\n");
    u.gw(&["commit", "-qam", "no hosts"]);
    u.c.w(&u.p.join("src2/kit.yaml"), "name: s2\nallowed_hosts: [GITEA.example]\n");
    u.c.w(&u.cf.join("machine.yaml"), format!("sources:\n  - {}\n", u.ps("src2")));
}
fn nohead(u: &U) {
    send(u);
    u.gw(&["remote", "set-head", "origin", "-d"]);
}
fn commitfail(u: &U) {
    send(u);
    u.script(&u.w.join(".git/hooks/commit-msg"), "#!/bin/sh\necho \"hook: no thanks\" >&2\nexit 1\n");
}
fn pushfail(u: &U) {
    send(u);
    u.script(&u.o.join("hooks/pre-receive"), "#!/bin/sh\necho \"denied by https://u:secret@gitea.example/x\" >&2\necho two >&2\necho three >&2\necho four >&2\nexit 1\n");
}
fn noorigin(u: &U) {
    u.skill("pfoo");
    u.gw(&["remote", "remove", "origin"]);
}
fn badmode(u: &U) {
    u.skill("pfoo");
    u.c.w(&u.w.join("kit.yaml"), "name: team\npush: maybe\n");
    u.gw(&["commit", "-qam", "mode"]);
}
fn locked(u: &U) {
    u.skill("pfoo");
    let _ = std::fs::create_dir_all(u.cf.join("sync.lock"));
}
fn kityaml(u: &U) {
    u.c.w(&u.w.join("kit.yaml"), "name: team\nallowed_hosts: [gitea.example]\nauthor_domains: [corp.example]\ncollect_sources:\n  - https://gitea.example/x\n");
    u.c.w(&u.w.join("rules/base.md"), "y\n");
}
fn badyaml(u: &U) {
    u.skill("pfoo");
    u.add(&u.w.join("kit.yaml"), "name: team\nnope\n");
}
fn odd(u: &U) {
    u.skill("pfoo");
    u.c.w(&u.w.join("rules/a\tb.md"), "x\n");
}
fn direct(u: &U) {
    let r2 = u.ps("two.git");
    u.c.run("git", &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &r2]);
    u.c.w(&u.w.join("kit.yaml"), "name: mine\npush: direct\nallowed_hosts: [gitea.example]\n");
    u.gw(&["commit", "-qam", "direct"]);
    u.gw(&["remote", "add", "two", &r2]);
    u.gw(&["push", "-q", "origin", "main"]);
    u.gw(&["push", "-q", "two", "main"]);
    u.gw(&["fetch", "-q", "origin"]);
    u.gw(&["fetch", "-q", "two"]);
    u.c.w(&u.w.join("rules/base.md"), "Mine.\n");
    other(u);
    u.extra.set(true);
}
fn behind(u: &U) {
    direct(u);
    u.gw(&["commit", "-q", "--allow-empty", "-m", "unpushed"]);
}
fn ahead(u: &U) {
    direct(u);
    let ot = u.p.join("other");
    u.c.run("git", &["clone", "-q", &s(&u.o), &s(&ot)]);
    u.git(&ot, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "theirs"]);
    u.git(&ot, &["push", "-q", "origin", "HEAD:main"]);
}
fn nobranch(u: &U) {
    direct(u);
    let r3 = u.ps("three.git");
    u.c.run("git", &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &r3]);
    u.gw(&["remote", "add", "three", &r3]);
}
fn dfail(u: &U) {
    direct(u);
    u.script(&u.p.join("two.git/hooks/pre-receive"), "#!/bin/sh\necho no >&2\nexit 1\n");
}
fn evil(u: &U) {
    direct(u);
    u.gw(&["config", "url.https://evil.example/.pushInsteadOf", &format!("{}/", s(&u.p))]);
}
fn detached(u: &U) {
    direct(u);
    u.gw(&["checkout", "-q", "--detach"]);
}
fn stale(u: &U) {
    u.skill("pfoo");
    for d in ["kit-push.old", "kit-push.new", "other.old"] {
        u.c.w(&u.p.join(format!("tmp/{d}/h")), "Authorization: token x\n");
    }
    u.c.run("touch", &["-t", "202001010000", &u.ps("tmp/kit-push.old"), &u.ps("tmp/other.old")]);
}
fn named(u: &U) {
    u.skill("pfoo");
    u.c.w(&u.cf.join("machine.yaml"), format!("sources:\n  - {}\n", s(&u.w)));
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("kit push's sending by kit-rs against bash's kept output: Linux's");
    }
    umask022();
    let mut g = Gold::new(c, "rs-push");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-push");
    }
    let t = c.dir();
    for k in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        c.env(k, "1700000000 +0000");
    }
    c.unenv("KIT_RS");
    let day = c.run("date", &["+%Y%m%d"]).text().to_string();
    g.add("DAY", &day);
    let path = c.run("sh", &["-c", "printf %s \"$PATH\""]).text().to_string();
    let curl = t.join("pbin/curl");
    c.w(&curl, CURL);
    chmod(&curl, 0o755);
    let p = t.join("pc");
    let u = U { c, t: t.clone(), w: p.join("work"), o: p.join("remote/acme/team.git"), cf: p.join("conf"), p, day: day.clone(), extra: Cell::new(false) };
    let r = t.join("pres");
    let _ = std::fs::create_dir_all(&r);
    c.w(&t.join("push.fall"), "");
    let (mut n_case, mut bad) = (0, String::new());
    let api = "KIT_GITEA_API=http://gitea.example/api/v1";
    let tok = "KIT_GITEA_TOKEN=fake-tok-123";
    let ts = s(&t);
    let (to_dir, to_notgit) = (format!("{ts}/pc/work"), format!("{ts}/pc/remote"));
    let mut case = |name: &str, setup: Setup, args: &[&str], env: &[&str], cd: Option<&Path>| {
        let want = g.next("case");
        let got = u.side(setup, args, env, cd, &path);
        c.w(&r.join(format!("{name}-gold")), &want);
        c.w(&r.join(format!("{name}-rs")), &got);
        n_case += 1;
        if want != got {
            bad += &format!(" {name}");
            c.say(&format!("  {name} (kit push {}):\n{}", args.join(" "), first_diff(&want, &got)));
        }
    };
    case("none", none, &[], &[], None);
    case("none-json", none, &["--json"], &[], None);
    case("other-json", other, &["--dry-run", "--json"], &[], None);
    case("dry", dry, &["--dry-run"], &[], None);
    case("dry-json", dry, &["--dry-run", "--json"], &[], None);
    case("dry-quiet", dry, &["--dry-run"], &["QUIET=1"], None);
    case("secret", secret, &[], &[], None);
    case("secret-json", secret, &["--dry-run", "--json"], &[], None);
    case("author", author, &[], &[], None);
    case("author-json", author, &["--dry-run", "--json"], &[], None);
    case("host", host, &["--dry-run"], &[], None);
    case("host-json", host, &["--json"], &[], None);
    case("send", send, &[], &[], None);
    case("send-api", send, &[], &["KIT_GITEA_API=http://gitea.example/api/v1/"], None);
    case("send-token", send, &[], &[api, tok], None);
    case("send-token-json", send, &["--json"], &[api, tok], None);
    case("send-500", send, &[], &[api, tok, "FAKE_CODE=500", "FAKE_BODY={\"message\": \"no\"}"], None);
    case("send-none", send, &["--json"], &[api, tok, "FAKE_CODE=000"], None);
    case("send-obj", send, &[], &[api, tok, "FAKE_BODY={\"html_url\": {\"a\": 1}}"], None);
    case("api-host", send, &[], &["KIT_GITEA_API=https://elsewhere.example/api/v1", tok], None);
    case("send-https", send, &[], &["KIT_GITEA_API=https://gitea.example/api/v1", tok], None);
    case("stale", stale, &["--dry-run"], &[], None);
    case("taken", taken, &[], &[], None);
    case("tokfile", tokfile, &[], &[], None);
    case("tokfile6", tokfile6, &["--json"], &[], None);
    case("insteadof", insteadof, &[], &[tok], None);
    case("notown", notown, &[], &[tok], None);
    case("nohead", nohead, &["--dry-run"], &[], None);
    case("commitfail", commitfail, &[], &[], None);
    case("commitfail-json", commitfail, &["--json"], &[], None);
    case("pushfail", pushfail, &[], &[], None);
    case("killed", send, &[], &[api, tok, "FAKE_KILL=1"], None);
    case("noorigin", noorigin, &[], &[], None);
    case("badmode", badmode, &["--json"], &[], None);
    case("locked", locked, &[], &["KIT_LOCK_WAIT=0"], None);
    case("locked-json", locked, &["--dry-run", "--json"], &["KIT_LOCK_WAIT=0"], None);
    case("kityaml", kityaml, &["--dry-run", "--json"], &[], None);
    case("badyaml", badyaml, &["--dry-run"], &[], None);
    case("odd", odd, &["--dry-run"], &[], None);
    case("direct", direct, &[], &[], None);
    case("direct-dry", direct, &["--dry-run", "--json"], &[], None);
    case("behind", behind, &[], &[], None);
    case("ahead", ahead, &[], &[], None);
    case("nobranch", nobranch, &["--json"], &[], None);
    case("dfail", dfail, &[], &[], None);
    case("evil", evil, &["--dry-run"], &[], None);
    case("detached", detached, &[], &[], None);
    case("named", named, &["--to", "work", "--dry-run"], &[], Some(&t));
    case("to-dir", dry, &["--to", &to_dir, "--dry-run", "--json"], &[], Some(&t));
    case("to-none", none, &["--to", "nowhere", "--json"], &[], Some(&t));
    case("to-notgit", none, &["--to", &to_notgit], &[], Some(&t));
    case("not-init", none, &["--dry-run", "--json"], &[], Some(&t));
    for a in ["--to", "--bogus", "--force", "--status --dry-run", "--auto --to x --json", "--to --json"] {
        let w: Vec<&str> = a.split(' ').collect();
        case(&format!("usage-{a}"), none, &w, &[], None);
    }
    drop(case);
    let rd = |n: &str| c.read(&r.join(n));
    let has_line = |x: &str, l: &str| x.lines().any(|y| y == l);
    c.check(&format!("kit push: kit-rs the same bytes as bash in all {n_case} cases (said, written, sent, the PR asked for)"), bad.is_empty(), &[&bad]);
    let st = rd("send-token-rs");
    let mid = st.split_once("== stdout").map(|(_, x)| x.split_once("== curl").map(|(m, _)| m).unwrap_or(x)).unwrap_or("");
    c.check(
        "kit push: the token never said or kept, curl reads it from a file only it can (600 in a 700 folder), gone after",
        !mid.contains("fake-tok") && st.lines().any(|l| l.starts_with("== h (-rw-------)")) && st.lines().any(|l| l.starts_with("== the folder (drwx------)")) && has_line(&st, "== tmp "),
        &[&st],
    );
    let k = rd("killed-rs");
    c.check(
        "kit push: interrupted while curl ran: 被中斷了, exit 130, temp folder and lock gone (kit-rs)",
        k.lines().any(|l| l.starts_with("== rc 130")) && k.contains("被中斷了") && has_line(&k, "== tmp ") && has_line(&k, "== lock "),
        &[&k],
    );
    c.check(
        "kit push: sent by kit-rs (branch on origin, PR asked for)",
        st.contains(&format!("refs/heads/kit/base-pnew-pfoo-{day} ")) && st.contains("已開 PR：http://gitea.example/acme/team/pulls/1"),
        &[&st],
    );
    let sh = rd("send-https-rs");
    c.check(
        "kit push: a token sent over http:// said (KIT_GITEA_API), not over https://",
        st.contains("Gitea token 會用明文送出") && !sh.contains("明文") && sh.contains("已開 PR"),
        &[&st, &sh],
    );
    c.check(
        "kit push: a killed push's temp folder (kit-push.*, over a minute old) cleared first; a new one and other names kept",
        has_line(&rd("stale-rs"), "== tmp kit-push.new other.old ") && has_line(&rd("stale-gold"), "== tmp kit-push.new other.old "),
        &[&rd("stale-rs")],
    );
    let fall = c.read(&t.join("push.fall"));
    c.check("kit push: a name kit does not take (push-odd): said, nothing sent", fall.lines().any(|l| l.starts_with("push-odd\tpush --dry-run")), &[&fall]);
    // (the runner's count of what kit-rs does not take, tests/rs-todo.txt: this section's too)
    if let Some(l) = c.getenv("KIT_RS_LOG") {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(l).and_then(|mut f| f.write_all(fall.as_bytes()));
    }
    chmod_u(&t, 0o700);
}
