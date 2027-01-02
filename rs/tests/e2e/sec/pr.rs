//! (#1532) kit pr: a cell's branch and PR by its role's line in office.conf, the same with Claude in it as with GPT; sent by the
//! patrol, never by the cell. The other side is a bare repo here, gh a fake that keeps its PRs in a file.
use crate::ctx::{Ctx, Out};

const GH: &str = r##"#!/bin/sh
# (run by kit mcp-out it has none of the cell's variables)
[ -n "$GHD" ] || { GHD=$(dirname "$0"); FARWEB=$GHD/../far/web.git; echo "bare ${SOME_API_KEY-unset}" >> "$GHD/log"; }
printf '%s\n' "$*" >> "$GHD/log"
case "$*" in
    *statusCheckRollup*) for h in "$@"; do [ "$l" = --head ] && break; l=$h; done; f=$(echo "$h" | tr / _); [ -f "$GHD/$f" ] || { echo '[]'; exit 0; }
        b=; [ -f "$GHD/$f.held" ] && b='{"name":"do-not-auto-merge"}'; st=OPEN; [ -f "$GHD/$f.shut" ] && st=CLOSED
        echo "[{\"state\":\"$st\",\"url\":\"https://x/pr/$f\",\"headRefOid\":\"$(git -C "$FARWEB" rev-parse "refs/heads/$h")\",\"isCrossRepository\":false,\"isDraft\":false,\"labels\":[$b],\"mergeStateStatus\":\"BLOCKED\",\"statusCheckRollup\":[{\"name\":\"fine\",\"conclusion\":\"SUCCESS\",\"status\":\"COMPLETED\"},{\"name\":\"slow\",\"conclusion\":\"\",\"status\":\"QUEUED\"},{\"name\":\"unit\",\"conclusion\":\"FAILURE\",\"detailsUrl\":\"https://x/actions/runs/1/job/77\"}]}]"; exit 0;;
    "run view --job 77 --log-failed"*) printf 'unit\tstep\tassert 1 == 2\nunit\tstep\tkey qtk_a1B2c3D4a1B2c3D4a1B2c3D4\n'; exit 0;;
    "pr close "*) touch "$GHD/$(basename "$3").shut"; exit 0;;
    "pr edit "*--add-label*) [ -e "$GHD/no-label" ] && exit 1; touch "$GHD/$(basename "$3").held"; exit 0;;
    "pr edit "*--remove-label*) mv "$GHD/$(basename "$3").held" "$GHD/was-held"; exit 0;;
esac
b=; h=; l=; for a in "$@"; do case "$l" in --head) h=$a;; --body-file) b=$a;; esac; l=$a; done
f="$GHD/$(echo "$h" | tr / _)"
case "$2" in
    list) [ -s "$GHD/looks" ] && { set -- $(head -1 "$GHD/looks"); sed 1d "$GHD/looks" > "$GHD/looks.n"; mv "$GHD/looks.n" "$GHD/looks"
            case "$1" in EMPTY) ;; HERE) echo "OPEN $(git -C "$FARWEB" rev-parse "refs/heads/$h") https://x/pr/9";; *) echo "OPEN $1 https://x/pr/9";; esac; exit 0; }
        [ -f "$GHD/then" ] && { [ -f "$GHD/looked" ] && { rm "$GHD/looked"; mv "$GHD/then" "$GHD/how"; } || touch "$GHD/looked"; }
        [ "$(cat "$GHD/how" 2>/dev/null)" = NONE ] && exit 0
        [ -f "$GHD/down" ] && { rm "$GHD/down"; echo "connection reset" >&2; exit 1; }
        [ -f "$GHD/blank" ] && exit 0
        [ -f "$f" ] && echo "$(cat "$GHD/how" 2>/dev/null || echo OPEN) $(cat "$GHD/behind" 2>/dev/null || git -C "$FARWEB" rev-parse "refs/heads/$h") https://x/pr/$(basename "$f")"; exit 0;;
    create) [ -f "$GHD/lost" ] && { rm "$GHD/lost"; touch "$GHD/down"; cp "$b" "$f"; echo "connection reset" >&2; exit 1; }
        [ -f "$GHD/broken" ] && { echo "pull request create failed: GraphQL: https://u:tok@x/ said no" >&2; exit 1; }; cp "$b" "$f"; echo made;;
esac
"##;

// (something changed under it, $GHD/do: right after the git command $GHD/cut names)
const GIT: &str = r##"#!/bin/sh
case " $* " in *" push "*) echo "$*" >> "$GHD/pushed";; esac
"$REALGIT" "$@"; r=$?
c=$(cat "$GHD/cut" 2>/dev/null); [ -n "$c" ] && case " $* " in *" $c "*) rm "$GHD/cut"; sh "$GHD/do";; esac
exit $r
"##;

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("unix only (a fake gh in sh)");
    }
    #[cfg(unix)]
    unix(t);
}
#[cfg(unix)]
fn unix(t: &mut Ctx) {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let (d, team) = (std::fs::canonicalize(t.dir()).unwrap(), t.team());
    let fb = d.join("fb");
    t.w(fb.join("gh"), GH);
    t.w(fb.join("git"), GIT);
    for x in ["gh", "git"] {
        std::fs::set_permissions(fb.join(x), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let git = t.run("sh", &["-c", "command -v git"]).text().trim().to_string();
    t.env("REALGIT", git);
    t.path_first(&[&fb]);
    // (this test's own folder is in the one for temporary files, where GPT may write; kit mcp-out asks for the role's file)
    let tmp = d.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    t.env("TMPDIR", &tmp);
    for n in ["maker", "two"] {
        t.w(std::path::Path::new(&team).join(format!("agents/{n}.md")), format!("---\nname: {n}\ntitle: {n}\ndescription: x\n---\nx\n"));
    }
    t.env("SOME_API_KEY", "LEAK");
    t.task_setup();
    t.hc_on();
    let conf = std::path::PathBuf::from(t.getenv("AGENTKIT_CONFIG").unwrap());
    t.kit(&["init", &team]);
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB", "HC_SCOPE", "HC_PEER"] {
        t.unenv(k);
    }
    t.env("KIT_RELAUNCH_WAIT", "1");
    t.env("GHD", &fb);
    t.env("FARWEB", d.join("far/web.git"));
    // the two repos on the other side, and a clone of each
    let far = |n: &str| d.join(format!("far/{n}.git"));
    for n in ["web", "tool"] {
        std::fs::create_dir_all(far(n)).unwrap();
        t.git(&far(n), &["init", "-q", "--bare", "-b", "main"]);
        let w = d.join(n);
        std::fs::create_dir_all(&w).unwrap();
        t.git(&w, &["init", "-q", "-b", "main"]);
        t.w(w.join("a"), "1\n");
        t.git(&w, &["add", "."]);
        t.git_commit(&w, "one");
        t.git(&w, &["remote", "add", "origin", &far(n).display().to_string()]);
        t.git(&w, &["push", "-q", "-u", "origin", "main"]);
    }
    let was = t.read(conf.join("office.conf"));
    t.w(conf.join("office.conf"), format!("{was}\nmachine=hm\nsend.repo.web=pr {} main\nsend.repo.tool=push {} main\nsend.ssh=~/.one\nsend.two=web nook/\nsend.maker=web nook/, web main, tool main, tool try/, tool refs/\n", far("web").display(), far("tool").display()));
    // c1: Claude's. g1: the same role with GPT in it, whose own tab.tsv says another. n1: a role with no line
    let sid = "01a2cd68-437d-76b3-b166-ab1624318131";
    for (x, role) in [("c1", "maker"), ("g1", "king"), ("n1", "other")] {
        t.w(conf.join(format!("tabs/{x}/tab.tsv")), format!("agent\t{role}\ntool\tclaude\ndir\t{}\n", d.join("web").display()));
    }
    t.w(conf.join("ctx/gpt-swap/g1"), format!("in\tclaude\tcodex\t{sid}\t1\tabc\tmaker\t{}\twhy\n", d.join("web").display()));
    let commit = |t: &Ctx, n: &str, x: &str| {
        t.w(d.join(n).join("a"), format!("{x}\n"));
        t.git(&d.join(n), &["add", "."]);
        t.git_commit(&d.join(n), x);
        t.git(&d.join(n), &["rev-parse", "HEAD"]).trim().to_string()
    };
    let there = |t: &Ctx, n: &str, b: &str| t.git(&far(n), &["for-each-ref", "--format=%(objectname)", &format!("refs/heads/{b}")]).trim().to_string();
    fn kit(t: &mut Ctx, x: &str, at: &std::path::Path, a: &[&str]) -> Out {
        t.cd(at);
        t.env("KIT_TAB", x);
        let o = t.kit(&[&["pr"], a].concat());
        t.unenv("KIT_TAB");
        o
    }
    let log = |t: &Ctx| t.read(conf.join("swap.log"));
    let last = |t: &Ctx, x: &str| log(t).lines().filter(|l| l.contains(&format!("\t{x}\t")) || l.contains(&format!(" {x} "))).next_back().unwrap_or("").to_string();
    let (web, tool) = (d.join("web"), d.join("tool"));
    t.w(d.join("body"), "what it does\n");
    let body = d.join("body").display().to_string();

    t.kit(&["task", "new", "a card", "--channel", "c", "--goal", "g", "--bounds", "b", "--verify", "v"]);
    // one role, two programs: the same words, the same end
    let mut same = vec![];
    for x in ["c1", "g1"] {
        t.git(&web, &["checkout", "-q", "-B", "w", "origin/main"]);
        let b = format!("nook/{x}-a-change-of-many-words-too-long-for-a-key");
        let h = commit(t, "web", &format!("by {x}"));
        let o = kit(t, x, &web, &["--to", "web", "--branch", &b, "--task", "1", "--title", "t", "--body-file", &body]);
        let early = there(t, "web", &b);
        let ev = o.text().split("on:pr-").nth(1).and_then(|r| r.split(['）', ')', ' ', '\n']).next()).unwrap_or("none").to_string();
        t.kit(&["task", "act", "1", &format!("wait {x}."), "--agent", "n1", "--wait", &format!("on:pr-{ev}")]);
        t.kit_capped(120, &["office", "patrol"]);
        let pr = t.read(fb.join(b.replace('/', "_")));
        t.check(&format!("pr {x}: its branch is there at that very commit, its PR open, by kit and not before the patrol"),
            o.rc == 0 && early.is_empty() && there(t, "web", &b) == h && pr.starts_with("what it does\n") && pr.contains(&format!("hm/{x}（maker）")) && last(t, x).contains("PR 開好了：https://x/pr/"), &[&o, &early, &h, &pr, &log(t)]);
        // (its cell told, and the action that waited for it goes on)
        let heard = |t: &Ctx, w: &str| t.hc_log().iter().any(|l| l.contains("send") && l.contains(x) && l.contains("[#1] kit pr") && l.contains(w));
        let w = t.kit(&["task", "show", "1"]);
        t.check(&format!("pr {x}: its cell is told the PR opened, the action that waited for it goes on"), heard(t, "https://x/pr/") && w.text().lines().any(|l| l.contains(&format!("wait {x}.")) && l.contains("到了：done")), &[&t.hc_log().join("\n"), &w, &log(t)]);
        // (a later commit: the same PR)
        let h = commit(t, "web", &format!("more by {x}"));
        kit(t, x, &web, &["--to", "web", "--branch", &b, "--title", "t"]);
        t.kit_capped(120, &["office", "patrol"]);
        let n = t.read(fb.join("log")).lines().filter(|l| l.contains("pr create") && l.contains(&b)).count();
        t.check(&format!("pr {x}: a later commit goes to the PR it has"), there(t, "web", &b) == h && n == 1 && last(t, x).contains("PR 是原本那個"), &[&h, &format!("{n}"), &last(t, x)]);
        // refused, with nothing left for kit
        let no = |t: &mut Ctx, a: &[&str]| {
            let o = kit(t, x, &web, a);
            (o.rc, o.text().replace(x, "X"))
        };
        let v = [no(t, &["--to", "web", "--branch", "t1d/a", "--title", "t"]), no(t, &["--to", "web", "--branch", "main", "--title", "t"]), no(t, &["--to", "else", "--branch", "nook/a", "--title", "t"]), no(t, &["--to", "web", "--branch", "nook/../main", "--title", "t"]), no(t, &[])];
        t.check(&format!("pr {x}: another's branch, the main of a repo with PRs, a repo or a name not its role's: no, and why"),
            v.iter().all(|o| o.0 == 1) && v[0].1.contains("不在裡面") && v[1].1.contains("只能經 PR") && v[4].1.contains("web nook/…"), &[&format!("{v:#?}")]);
        same.push(format!("{v:?}"));
    }
    // (#1536) looked at, held and closed by kit mcp-out: what this cell sent, no other's
    let call = |t: &Ctx, x: &str, n: &str, b: &str| t.kit_in(&format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"pr_{n}\",\"arguments\":{{\"repo\":\"web\",\"branch\":\"{b}\"}}}}}}\n"), &["mcp-out", x]).text().to_string();
    let b = |x: &str| format!("nook/{x}-a-change-of-many-words-too-long-for-a-key");
    // (#1536) one already open that kit has no note of: sent to again, it is still not that cell's
    let note = conf.join("ctx/pr/sent").join(format!("web-{}", b("g1").replace('/', "..")));
    std::fs::rename(&note, d.join("note")).unwrap();
    kit(t, "c1", &web, &["--to", "web", "--branch", &b("g1"), "--title", "t"]);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("mcp-out pr: one that was open before, and kit does not know by whom: sending to it makes it nobody's", last(t, "c1").contains("PR 是原本那個") && !note.exists(), &[&last(t, "c1")]);
    std::fs::rename(d.join("note"), &note).unwrap();
    let none = call(t, "g1", "status", &b("g1"));
    let was = t.read(conf.join("office.conf"));
    t.w(conf.join("office.conf"), format!("{was}out.maker=pr\n"));
    let seen = ["c1", "g1"].map(|x| call(t, x, "status", &b("g1")));
    t.check("mcp-out pr: how it is, its checks, the end of what the red one said with the key out; the same with Claude; gh with none of the cell's variables",
        none.contains("isError") && seen[0] == seen[1] && ["OPEN https://x/pr/", "1 個過或略過，1 個在跑，1 個沒過", "在跑：slow", "沒過：unit（FAILURE）", "assert 1 == 2"].iter().all(|w| seen[0].contains(w)) && !seen[0].contains("qtk_") && t.read(fb.join("log")).contains("bare unset") && !t.read(fb.join("log")).contains("LEAK"), &[&none, &seen[0], &seen[1]]);
    let not = [call(t, "c1", "close", &b("g1")), call(t, "c1", "hold", &b("g1")), call(t, "g1", "close", "t1d/a"), call(t, "g1", "close", "nook/none"), call(t, "g1", "unhold", &b("g1"))];
    let f = fb.join(b("g1").replace('/', "_"));
    let (held, shut) = (f.with_extension("held"), f.with_extension("shut"));
    t.check("mcp-out pr: another cell's, a branch not its role's, no PR, no label there: nothing done", not.iter().all(|o| o.contains("isError")) && not[0].contains("不是這格") && not[2].contains("不在裡面") && !held.exists() && !shut.exists(), &[&format!("{not:#?}")]);
    // (the label there from before is another's)
    t.w(&held, "");
    let (no, no2) = (call(t, "g1", "hold", &b("g1")), call(t, "g1", "unhold", &b("g1")));
    let stays = held.exists();
    std::fs::remove_file(&held).unwrap();
    let on = call(t, "g1", "hold", &b("g1"));
    let there_ = held.exists();
    let blind = call(t, "g1", "unhold", &b("g1"));
    let h = there(t, "web", &b("g1"));
    let said = t.home().join("reviewer");
    t.w(said.join("kit-a.txt"), format!("要改 {h}（第 2 點）\nx\n"));
    t.w(said.join("kit-b.txt"), format!("給過 {h}\n"));
    let turned = call(t, "g1", "unhold", &b("g1"));
    let still = held.exists();
    t.w(said.join("kit-a.txt"), format!("要改 {}\n要改 {h} 是舊的\n", "1".repeat(40)));
    t.check("mcp-out pr: the label stays while a review turned that commit down, or none can be looked through", blind.contains("看不了審查紀錄") && turned.contains("退回了這一版（kit-a.txt）") && still, &[&blind, &turned]);
    let off = call(t, "g1", "unhold", &b("g1"));
    t.check("mcp-out pr: only a label it put there itself is taken off", no.contains("不是這次貼的") && no2.contains("要貼的人") && stays && on.contains("貼上") && there_ && off.contains("拿掉") && !held.exists(), &[&no, &no2, &on, &off]);
    t.w(fb.join("no-label"), "");
    let on = call(t, "g1", "hold", &b("g1"));
    std::fs::remove_file(fb.join("no-label")).unwrap();
    t.w(&held, "");
    let off = call(t, "g1", "unhold", &b("g1"));
    t.check("mcp-out pr: one it could not put there is another's when it is there later", on.contains("isError") && off.contains("要貼的人") && held.exists(), &[&on, &off]);
    std::fs::remove_file(&held).unwrap();
    let o = call(t, "g1", "close", &b("g1"));
    let again = call(t, "g1", "close", &b("g1"));
    t.check("mcp-out pr: its own closed, once", o.contains("關掉了") && shut.exists() && again.contains("不是開著的"), &[&o, &again]);
    std::fs::remove_file(&shut).unwrap();
    t.w(conf.join("office.conf"), was);
    t.check("pr: the same answers with Claude in the cell as with GPT", same[0] == same[1], &[&same[0], &same[1]]);
    let o = kit(t, "n1", &web, &["--to", "web", "--branch", "nook/n", "--title", "t"]);
    t.check("pr: a role with no line in office.conf: nothing", o.rc == 1 && o.has("還沒有設定") && !conf.join("tabs/n1/cache/pr").exists(), &[&o]);

    // what is left there by hand is asked of the same table, by the role kit knows
    let pr = conf.join("tabs/g1/cache/pr");
    let ask = |t: &Ctx, n: &str, r: &str, b: &str, h: &str| t.w(pr.join(format!("{n}.txt")), format!("repo: {r}\nbranch: {b}\nsha: {h}\nrole: maker\ntitle: t\n\n"));
    let h = t.git(&web, &["rev-parse", "HEAD"]).trim().to_string();
    let pack = |t: &Ctx, n: &str| t.git(&web, &["bundle", "create", &pr.join(format!("{n}.bundle")).display().to_string(), "HEAD", "^origin/main"]);
    let c1 = "nook/c1-a-change-of-many-words-too-long-for-a-key";
    for (n, b, s) in [("h-main", "main", h.as_str()), ("h-other", "t1d/x", &h), ("h-sha", "nook/sha", &"1".repeat(40)), ("h-over", c1, &h)] {
        ask(t, n, "web", b, s);
        pack(t, n);
    }
    let before = (there(t, "web", "main"), there(t, "web", c1));
    // (no bundle but a word of where another repo is: one of this machine's the cell was not given)
    let hid = d.join("hidden");
    t.git(&d, &["clone", "-q", &web.display().to_string(), &hid.display().to_string()]);
    let sec = commit(t, "hidden", "not to be sent");
    ask(t, "h-dir", "web", "nook/dir", &sec);
    t.w(pr.join("h-dir.bundle"), format!("gitdir: {}\n", hid.join(".git").display()));
    // (no more of a bundle than its first line; one whose commits below it are not here; a request of the role it had before)
    ask(t, "h-torn", "web", "nook/torn", &h);
    t.w(pr.join("h-torn.bundle"), "# v2 git bundle\nnot one\n");
    let sec2 = commit(t, "hidden", "on top of that");
    ask(t, "h-gap", "web", "nook/gap", &sec2);
    t.git(&hid, &["bundle", "create", &pr.join("h-gap.bundle").display().to_string(), "HEAD", "^HEAD~1"]);
    pack(t, "h-was");
    t.w(pr.join("h-was.txt"), format!("repo: web\nbranch: nook/was\nsha: {h}\nrole: two\ntitle: t\n\n"));
    symlink(pr.join("h-over.bundle"), pr.join("h-link.bundle")).unwrap();
    ask(t, "h-link", "web", "nook/link", &h);
    t.kit_capped(120, &["office", "patrol"]);
    let l = log(t);
    t.check("pr: left by hand: the main of a repo with PRs, another's branch, another commit than it says, a branch that would lose commits, a link, a repo elsewhere, a torn or lacking bundle, another role's: none sent",
        before == (there(t, "web", "main"), there(t, "web", c1)) && ["t1d/x", "nook/sha", "nook/link", "nook/dir", "nook/torn", "nook/gap", "nook/was"].iter().all(|b| there(t, "web", b).is_empty())
            && l.contains("h-main：沒送成") && l.contains("h-other：沒送成") && l.contains("跟送件單寫的不一樣") && l.contains("推了會蓋掉") && l.contains("h-link.bundle 不是一般的檔案") && l.contains("h-dir.bundle 不是 git bundle") && l.matches("送來的包壞了").count() == 2 && l.contains("送件時是 two"), &[&l]);
    let n = l.lines().count();
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: one that was refused is not tried each round", log(t).lines().count() == n, &[&log(t)]);

    // the whole folder a link: nothing read, nothing written through it
    let (real, n) = (d.join("moved"), log(t).lines().count());
    std::fs::rename(&pr, &real).unwrap();
    symlink(&real, &pr).unwrap();
    t.w(real.join("h-new.txt"), t.read(real.join("h-main.txt")));
    let o = kit(t, "g1", &web, &["--to", "web", "--branch", "nook/c", "--title", "t"]);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: the folder itself a link: kit neither reads nor writes there", o.rc == 1 && o.has("是連結") && log(t).lines().count() == n && !real.join(format!("nook-c-{}.txt", &h[..8])).exists(), &[&o, &log(t)]);
    std::fs::remove_file(&pr).unwrap();
    std::fs::rename(&real, &pr).unwrap();
    let _ = std::fs::remove_file(pr.join("h-new.txt"));

    // a PR that could not be opened: said, no login in it; once more when asked again
    t.w(fb.join("broken"), "");
    t.git(&web, &["checkout", "-q", "-B", "w", "origin/main"]);
    commit(t, "web", "third");
    let again = ["--to", "web", "--branch", "nook/b", "--title", "t"];
    kit(t, "g1", &web, &again);
    t.kit_capped(120, &["office", "patrol"]);
    let a = last(t, "g1");
    let _ = std::fs::remove_file(fb.join("broken"));
    kit(t, "g1", &web, &again);
    t.kit_capped(120, &["office", "patrol"]);
    let a2 = last(t, "g1");
    kit(t, "g1", &web, &[&again[..], &["--again"]].concat());
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: one that could not be opened: said, with no login in it; opened when its cell looked and says so, not before", a2.contains("什麼都沒送") && a.contains("沒看到開成") && !a.contains("tok") && last(t, "g1").contains("PR 開好了"), &[&a, &last(t, "g1")]);

    // what is changed while git is at work: before the push, nothing goes; after it, no PR. The right taken away; another role that
    // has it as well; another login
    let (oc, m) = (conf.join("office.conf"), conf.join("ctx/gpt-swap/g1"));
    let (had, mk) = (t.read(&oc), t.read(&m));
    let of = |from: &str, to: &str, f: &std::path::Path| format!("sed 's#{from}#{to}#' '{0}' > '{0}.n'; mv '{0}.n' '{0}'\n", f.display());
    let mut v = vec![];
    for (n, act, say) in [("right", of("^send.maker=.*", "", &oc), "還沒有設定"), ("role", of("maker", "two", &m), "這格現在是 two"), ("login", of("~/.one", "~/.two", &oc), "剛改過")] {
        for w in ["rev-list", "push"] {
            let (b, made) = (format!("nook/{n}-{w}"), t.read(fb.join("log")).matches("pr create").count());
            kit(t, "g1", &web, &["--to", "web", "--branch", &b, "--title", "t"]);
            t.w(fb.join("do"), &act);
            t.w(fb.join("cut"), w);
            t.kit_capped(120, &["office", "patrol"]);
            let l = last(t, "g1");
            v.push((there(t, "web", &b).is_empty() == (w == "rev-list") && t.read(fb.join("log")).matches("pr create").count() == made && l.contains(say), b, l));
            t.w(&oc, &had);
            t.w(&m, &mk);
        }
    }
    t.check("pr: a right, the role or the login changed meanwhile: not pushed; pushed already, no PR", v.iter().all(|x| x.0), &[&format!("{v:#?}")]);
    // the PR there is, at another commit: not said to be this one's. One opened with the answer lost: not known, and found when asked again
    t.w(fb.join("behind"), "0".repeat(40));
    let c = commit(t, "web", "fourth");
    kit(t, "g1", &web, &again);
    t.kit_capped(120, &["office", "patrol"]);
    let l = last(t, "g1");
    std::fs::remove_file(fb.join("behind")).unwrap();
    t.w(fb.join("lost"), "");
    let lost = ["--to", "web", "--branch", "nook/lost", "--title", "t"];
    kit(t, "g1", &web, &lost);
    t.kit_capped(120, &["office", "patrol"]);
    let l2 = last(t, "g1");
    kit(t, "g1", &web, &lost);
    t.kit_capped(120, &["office", "patrol"]);
    let l3 = last(t, "g1");
    let whose = t.read(conf.join("ctx/pr/sent/web-nook..lost"));
    t.check("mcp-out pr: one opened with its answer lost is the cell's that asked for it", whose.ends_with("\tg1\tmaker\n"), &[&whose]);
    let n = t.read(fb.join("log")).lines().filter(|l| l.contains("pr create") && l.contains("nook/lost")).count();
    // (taken there, and not seen by any look since: still not asked for again)
    t.w(fb.join("blank"), "");
    t.w(fb.join("lost"), "");
    let dark = ["--to", "web", "--branch", "nook/dark", "--title", "t"];
    let mut d3 = vec![];
    for _ in 0..3 {
        kit(t, "g1", &web, &dark);
        t.kit_capped(120, &["office", "patrol"]);
        d3.push(last(t, "g1"));
    }
    let nd = |t: &Ctx| t.read(fb.join("log")).lines().filter(|l| l.contains("pr create") && l.contains("nook/dark")).count();
    let dn = nd(t);
    // (however long ago; a later commit does not go to that branch either, not with --again; nor another cell's of that role, by
    // --again at that very commit; nor is one seen at another commit that one; nor is a record that is torn, or another's, none)
    let dm = conf.join("ctx/pr/asked/web-nook..dark");
    let note = t.read(&dm);
    let aged = note.replacen(note.split('\t').next().unwrap_or(""), "1", 1);
    t.w(&dm, &aged);
    let at = there(t, "web", "nook/dark");
    let more = [&dark[..], &["--again"]].concat();
    let pushes = |t: &Ctx| t.read(fb.join("pushed")).lines().count();
    let p0 = pushes(t);
    let mut kept = vec![];
    let mut left = |t: &mut Ctx, n: &str, x: &str, a: &[&str], rec: &str, say: &str| {
        t.w(&dm, rec);
        kit(t, x, &web, a);
        t.kit_capped(120, &["office", "patrol"]);
        kept.push((last(t, x).contains(say) && last(t, x).contains("什麼都沒送") && t.read(&dm) == rec && there(t, "web", "nook/dark") == at && nd(t) == 1 && pushes(t) == p0, n.to_string(), last(t, x)));
    };
    left(t, "another cell, --again", "c1", &more, &aged, "上次由 g1（maker）");
    let c2 = commit(t, "web", "fifth");
    left(t, "a later commit", "g1", &dark, &aged, "查不到那一個");
    left(t, "a later commit, --again", "g1", &more, &aged, "查不到那一個");
    std::fs::remove_file(fb.join("blank")).unwrap();
    t.w(fb.join("behind"), "0".repeat(40));
    left(t, "one at another commit", "g1", &dark, &aged, "查不到那一個");
    std::fs::remove_file(fb.join("behind")).unwrap();
    left(t, "torn", "g1", &more, "1\tx\n", "讀不懂");
    left(t, "of another main", "g1", &more, &aged.replace("\tmain\t", "\told\t"), "對不上");
    t.check("pr: one that may have been opened: its record, its branch and its PR stay as they are until that very one is seen, or its own cell says so of that very commit",
        dn == 1 && d3[0].contains("沒看到開成") && d3[2].contains("什麼都沒送") && note.contains(&at) && kept.iter().all(|x| x.0), &[&format!("{d3:#?} {dn} {note}"), &format!("{kept:#?}")]);
    // (there after all, closed since: said, and nothing sent; then the later commit goes, with a PR of its own)
    t.w(&dm, &aged);
    t.w(fb.join("how"), "CLOSED");
    kit(t, "g1", &web, &dark);
    t.kit_capped(120, &["office", "patrol"]);
    let (shut, same) = (last(t, "g1"), there(t, "web", "nook/dark") == at && !dm.exists() && nd(t) == 1);
    t.git(&web, &["checkout", "-q", "HEAD~1"]);
    kit(t, "g1", &web, &dark);
    t.kit_capped(120, &["office", "patrol"]);
    let twice = last(t, "g1");
    t.git(&web, &["checkout", "-q", "w"]);
    t.check("pr: one that was opened, and closed or merged since: said, not opened again", same && shut.contains("PR 已經關掉：https://x/pr/") && shut.contains("什麼都沒送") && twice.contains("沒有再開") && nd(t) == 1, &[&shut, &twice]);
    // (there and open: the later commit goes to it)
    std::fs::remove_file(fb.join("how")).unwrap();
    t.w(&dm, &aged);
    kit(t, "g1", &web, &dark);
    t.kit_capped(120, &["office", "patrol"]);
    let seen = last(t, "g1");
    t.check("pr: one seen at last, at its commit: a later commit goes to that one", seen.contains("PR 是原本那個") && there(t, "web", "nook/dark") == c2 && !dm.exists() && nd(t) == 1, &[&seen]);
    // (closed, merged or gone between the first look and the next: not opened again, its branch moved or not; nor one not seen at first
    // and seen closed at that commit then)
    let mut v = vec![];
    for (n, first, then, new) in [("closed", "OPEN", "CLOSED", false), ("merged", "OPEN", "MERGED", false), ("gone", "OPEN", "NONE", false), ("gone, a later commit", "OPEN", "NONE", true), ("late", "NONE", "CLOSED", false)] {
        if new {
            commit(t, "web", n);
        }
        let made = nd(t);
        t.w(fb.join("how"), first);
        t.w(fb.join("then"), then);
        kit(t, "g1", &web, &dark);
        t.kit_capped(120, &["office", "patrol"]);
        let l = last(t, "g1");
        v.push((nd(t) == made && !fb.join("then").exists() && !dm.exists() && l.contains("沒送成") && l.contains(match then { "CLOSED" => "已經關掉", "MERGED" => "已經合併", _ => "不在了" }), n, l));
        std::fs::remove_file(fb.join("how")).unwrap();
    }
    t.check("pr: one closed, merged or gone while kit is at it: said, not opened again", v.iter().all(|x| x.0), &[&format!("{v:#?}")]);
    // (none at first, then one at an older commit, once to three times: gone again is not none; come to this commit it is the one)
    let (old, mut v) = ("0".repeat(40), vec![]);
    for (n, end) in [(1, "EMPTY"), (2, "EMPTY"), (3, "EMPTY"), (1, "HERE"), (3, "HERE")] {
        commit(t, "web", &format!("{n} {end}"));
        let made = nd(t);
        t.w(fb.join("looks"), format!("EMPTY\n{}{end}\n", format!("{old}\n").repeat(n)));
        kit(t, "g1", &web, &dark);
        t.kit_capped(120, &["office", "patrol"]);
        let l = last(t, "g1");
        v.push((nd(t) == made && t.read(fb.join("looks")).is_empty() && l.contains(if end == "HERE" { "PR 是原本那個" } else { "不在了" }), n, end, l));
    }
    t.check("pr: one seen at an older commit between two looks at nothing: not opened again; seen at this commit in the end: that one", v.iter().all(|x| x.0), &[&format!("{v:#?}")]);
    t.check("pr: a PR at another commit is no success; one whose answer was lost is not known, and not opened twice",
        there(t, "web", "nook/b") == c && l.contains("不在這個 commit") && l2.contains("沒看到開成") && n == 1 && l3.contains("PR 是原本那個"), &[&l, &l2, &l3, &format!("{n}")]);
    // another round at it: this one leaves it all to that
    let held = std::fs::OpenOptions::new().append(true).open(conf.join("ctx/pr/.lock")).unwrap();
    held.try_lock().unwrap();
    kit(t, "g1", &web, &["--to", "web", "--branch", "nook/two", "--title", "t"]);
    t.kit_capped(120, &["office", "patrol"]);
    let run = t.kit_capped(120, &["office", "pr-run", "g1"]);
    let none = there(t, "web", "nook/two").is_empty();
    drop(held);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: one at a time on this machine, and what waited goes after", none && run.rc == 0 && !there(t, "web", "nook/two").is_empty(), &[&run, &last(t, "g1")]);
    // a mark nobody can read: no role at all, not tab.tsv's
    let tt = t.read(conf.join("tabs/g1/tab.tsv"));
    kit(t, "g1", &web, &["--to", "web", "--branch", "nook/mark", "--title", "t"]);
    t.w(conf.join("tabs/g1/tab.tsv"), tt.replace("king", "maker"));
    t.w(&m, "torn");
    let o = kit(t, "g1", &web, &["--to", "web", "--branch", "nook/mark2", "--title", "t"]);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: a mark of another program nobody can read: refused, whatever tab.tsv says", o.rc == 1 && o.has("認不出這格的角色") && there(t, "web", "nook/mark").is_empty() && last(t, "g1").contains("認不出這格的角色"), &[&o, &last(t, "g1")]);
    t.w(&m, mk);
    t.w(conf.join("tabs/g1/tab.tsv"), tt);

    // a repo with no PRs: its main only for what a card says passed review
    t.git(&tool, &["checkout", "-q", "-B", "w", "origin/main"]);
    let h = commit(t, "tool", "two");
    kit(t, "g1", &tool, &["--to", "tool", "--branch", "try/a"]);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: a repo with no PRs: a branch of its own goes with no review", there(t, "tool", "try/a") == h && last(t, "g1").contains("推上 tool 的 try/a"), &[&last(t, "g1")]);
    kit(t, "g1", &tool, &["--to", "tool", "--branch", "refs/scratch/a"]);
    t.kit_capped(120, &["office", "patrol"]);
    let o = kit(t, "g1", &tool, &["--to", "tool", "--branch", "refs/heads/main"]);
    t.check("pr: a ref that is no branch goes where it says; main by its long name does not get round the review",
        t.git(&far("tool"), &["for-each-ref", "--format=%(objectname)", "refs/scratch/a"]).trim() == h && o.rc == 1 && o.has("refs/heads/") && there(t, "tool", "main") != h, &[&last(t, "g1"), &o]);
    let id = t.kit(&["task", "new", "a card", "--channel", "c", "--goal", "g", "--bounds", "b", "--verify", "v"]);
    let q: String = id.text().split('#').nth(1).unwrap_or("").chars().take_while(char::is_ascii_digit).collect();
    let first = there(t, "tool", "main");
    let main = ["--to", "tool", "--branch", "main", "--task", q.as_str()];
    kit(t, "g1", &tool, &main);
    t.kit_capped(120, &["office", "patrol"]);
    let (no, at) = (last(t, "g1"), there(t, "tool", "main"));
    let ok = t.kit(&["task", "set", &q, "reviewed", &h]);
    let two = kit(t, "g1", &tool, &main);
    t.kit_capped(120, &["office", "patrol"]);
    t.check("pr: its main: not before a card says that commit passed review, then yes", !q.is_empty() && no.contains("要先審過") && at == first && ok.rc == 0 && there(t, "tool", "main") == h, &[&id, &no, &ok, &last(t, "g1"), &two, &log(t), &t.kit(&["task", "show", &q, "--json"])]);
    let o = { t.env("KIT_TAB", "g1"); let o = t.kit(&["office", "pr-run", "c1"]); t.unenv("KIT_TAB"); o };
    t.check("pr: the sending itself is the patrol's alone", o.rc == 1 && o.has("只由這台的"), &[&o]);
}
