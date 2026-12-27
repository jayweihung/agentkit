//! (#1262) office.conf brief=must: a card says its goal, bounds and verify. A cell opens none without them, the one on it is
//! asked for what is missing before it stops, no 驗收 is put to the owner and no card closed until they are there.
use crate::ctx::{Ctx, Out};

/// kit ARGS from tab W ("": the owner's own shell)
fn kt(t: &mut Ctx, w: &str, a: &[&str]) -> Out {
    if w.is_empty() { t.unenv("KIT_TAB") } else { t.env("KIT_TAB", w) }
    let o = t.kit(a);
    t.unenv("KIT_TAB");
    o
}

pub fn run(t: &mut Ctx) {
    t.task_setup();
    let c = t.task_dir().join("conf");
    let off = kt(t, "t7", &["task", "new", "沒開這個設定的辦公室"]);
    let off_left = kt(t, "t7", &["task", "stopcheck"]);
    t.check("no brief= in office.conf: a cell opens a card with a title alone, and is asked nothing", off.rc == 0 && !off_left.has("還沒寫"), &[&off, &off_left]);

    // two more cells: t9 (a role whose tools.only has no shell), t10
    let src = t.task_dir().join("src");
    t.w(&c.join("machine.yaml"), format!("name: here\nsources:\n  - {}\n", src.to_string_lossy().replace('\\', "/")));
    t.w(&src.join("kit.yaml"), "name: src\n");
    t.w(&src.join("agents/tutor.md"), "---\nname: tutor\ntools:\n  only: [mcp__jobs__next, mcp__kit-task__done]\n---\nx\n");
    t.w(&c.join("tabs/t9/tab.tsv"), "agent\ttutor\n");
    t.w(&c.join("tabs/t10/tab.tsv"), "agent\tops\n");
    t.w(&c.join("office.conf"), "brief=must\n");

    let (g, b, v) = ("報表的欄位不會被切掉", "只改畫面，不動資料", "窄視窗截圖看得到全部欄位");
    let n0 = kt(t, "t7", &["task", "new", "報表欄位被切掉"]);
    let n1 = kt(t, "t7", &["task", "new", "報表欄位被切掉", "--goal", g, "--verify", v]);
    let n2 = kt(t, "t7", &["task", "new", "報表欄位被切掉", "--goal", g, "--bounds", "沒有", "--verify", v]);
    let n3 = kt(t, "t7", &["task", "new", "報表欄位被切掉", "--goal", "報表欄位被切掉", "--bounds", b, "--verify", v]);
    let none = !c.join("notes/tasks/2.tsv").exists();
    let ok = kt(t, "t7", &["task", "new", "報表欄位被切掉", "--goal", g, "--bounds", b, "--verify", v]);
    let show = kt(t, "", &["task", "show", "2"]);
    t.check(
        "task new from a cell: refused without its goal, bounds and verify (the missing ones named, how to write them), or with one too short or the title again; nothing opened. With them: on the card",
        n0.rc != 0 && n0.has("還少目標、邊界條件、驗收方式") && n0.has("--goal") && n1.rc != 0 && n1.has("還少邊界條件：") && n2.rc != 0 && n2.has("邊界條件太短") && n3.rc != 0 && n3.has("目標跟標題一樣") && none
            && ok.rc == 0 && show.has(&format!("目標：{g}")) && show.has(b) && show.has(v),
        &[&n0, &n1, &n2, &n3, &ok, &show],
    );

    // the owner's own card (#3): opened as it is; its taker is asked for the three, one written: the two left, all: nothing
    let own = kt(t, "", &["task", "new", "手機看不到今天的報表", "--by-owner"]);
    let took = kt(t, "t8", &["task", "take", "3"]);
    let l0 = kt(t, "t8", &["task", "stopcheck"]);
    let j0 = kt(t, "t8", &["task", "stopcheck", "--json"]);
    let other = kt(t, "t7", &["task", "stopcheck"]);
    let short = kt(t, "t8", &["task", "set", "3", "goal", "做好"]);
    kt(t, "t8", &["task", "set", "3", "goal", g]);
    let l1 = kt(t, "t8", &["task", "stopcheck"]);
    let acc0 = kt(t, "t8", &["pending", "add", "驗收：手機的報表", "--task", "3", "--how", "身分：使用者；在哪：手機；跑了：打開報表", "--no-shot", "測試", "--choice", "通過", "--choice", "要改"]);
    let done0 = kt(t, "t8", &["task", "done", "3", "先看窄視窗", "--proof", "測過#1"]);
    let all0 = kt(t, "t8", &["task", "done", "3", "先看窄視窗", "--proof", "測過#1", "--all"]);
    let st0 = kt(t, "t8", &["task", "set", "3", "state", "done"]);
    t.check(
        "the owner's card: opened with a title alone; its taker (no other cell) asked at stopcheck for what is missing, --json kind brief; a 驗收, task done (--all with nothing left open too) and set state done refused until written",
        own.rc == 0
            && took.has("  目標：還沒寫") && took.has("  邊界條件：還沒寫") && took.has("  驗收方式：還沒寫")
            && l0.has("任務 #3 還沒寫：目標、邊界條件、驗收方式（寫：kit task set 3 goal|bounds|verify")
            && j0.has("{\"id\": 3, \"kind\": \"brief\", \"text\": \"目標、邊界條件、驗收方式\"}")
            && other.rc == 0 && !other.has("任務 #3")
            && short.rc != 0 && short.has("目標太短")
            && l1.has("任務 #3 還沒寫：邊界條件、驗收方式（")
            && [&acc0, &done0, &all0, &st0].iter().all(|o| o.rc != 0 && o.has("任務 #3 還沒寫邊界條件、驗收方式：kit task set 3 bounds")),
        &[&own, &took, &l0, &j0, &other, &short, &l1, &acc0, &done0, &all0, &st0],
    );
    kt(t, "t8", &["task", "set", "3", "bounds", b]);
    kt(t, "t8", &["task", "set", "3", "verify", v]);
    let l2 = kt(t, "t8", &["task", "stopcheck"]);
    let done1 = kt(t, "t8", &["task", "done", "3", "先看窄視窗", "--proof", "測過#1"]);
    t.check("the three written: nothing asked, the card closes", !l2.has("還沒寫") && done1.rc == 0, &[&l2, &done1]);

    // clear enough: not a word that puts it off, nor another of the three again; a long one that speaks of one is fine
    let words = [("goal", "之後再補上來"), ("bounds", "同標題同標題"), ("verify", b)].map(|(k, x)| kt(t, "t8", &["task", "set", "2", k, x]));
    let long = kt(t, "t8", &["task", "set", "2", "bounds", "只改畫面，不動資料；待補的欄位照舊顯示空白，不順便改"]);
    t.check(
        "a short one that puts it off, or says what another of the three says: refused; a long one with such a word in it: taken",
        words[0].has("目標沒有寫出內容") && words[1].has("邊界條件沒有寫出內容") && words[2].has("驗收方式跟另一欄一樣") && words.iter().all(|o| o.rc != 0) && long.rc == 0,
        &[&words[0], &words[1], &words[2], &long],
    );

    // looked at again on the way: who takes it reads the three; one rewritten is told to who is still at it, not to who did it
    let take = kt(t, "t8", &["task", "take", "2"]);
    t.hc_on();
    kt(t, "t7", &["task", "take", "2"]);
    let re = kt(t, "t7", &["task", "set", "2", "verify", "窄視窗和手機的截圖都看得到全部欄位"]);
    let log = t.hc_log();
    let same = kt(t, "t7", &["task", "set", "2", "verify", "窄視窗和手機的截圖都看得到全部欄位"]);
    let log2 = t.hc_log();
    t.hc_off();
    let told: Vec<&String> = log.iter().filter(|l| l.contains("改了這個任務的驗收方式")).collect();
    t.check(
        "task take says the three and that anyone may rewrite them; a rewrite is told once to the others at the card with what it was, the same words again to no one",
        take.has(&format!("目標：{g}")) && take.has("誰都可以改：kit task set 2 goal|bounds|verify")
            && re.rc == 0 && told.len() == 1 && told[0].contains("t8") && told[0].contains(&format!("（原本：{v}）")) && same.rc == 0 && log2.iter().filter(|l| l.contains("改了這個任務的")).count() == 1,
        &[&take, &re, &same, &log2.join("\n")],
    );

    // #4: a cell with no shell took it first: the next one on it is asked; #5: nobody else on it: the cell that opened it
    kt(t, "", &["task", "new", "核對三頁的來源", "--to", "t9", "--by-owner"]);
    let alone = kt(t, "t9", &["task", "stopcheck"]);
    kt(t, "t10", &["task", "take", "4"]);
    let (m, x) = (kt(t, "t9", &["task", "stopcheck"]), kt(t, "t10", &["task", "stopcheck"]));
    t.check("a taker with no shell cannot write them: not asked, the next one on the card is", !alone.has("還沒寫") && !m.has("還沒寫") && x.has("任務 #4 還沒寫："), &[&alone, &m, &x]);

    // given up with work left: closed as it is; a card a program opened is asked nothing
    kt(t, "t10", &["task", "act", "4", "看第一頁"]);
    let drop = kt(t, "t10", &["task", "done", "4", "不做了，來源站關了", "--proof", "測過#1", "--all"]);
    kt(t, "", &["task", "new", "夜間備份失敗"]);
    kt(t, "t8", &["task", "take", "5"]);
    let ev = kt(t, "t8", &["task", "stopcheck"]);
    let evd = kt(t, "t8", &["task", "done", "5", "先看磁碟空間", "--proof", "測過#1"]);
    t.check("task done --all with work left, and a card a program opened (no cell): not asked", drop.rc == 0 && !ev.has("還沒寫") && evd.rc == 0, &[&drop, &ev, &evd]);

    // every action done for hours: the patrol closes a card that never needed them (off), not one that lacks them
    kt(t, "", &["task", "new", "清掉舊的暫存檔"]);
    let f = c.join("notes/tasks/6.tsv");
    kt(t, "t8", &["task", "take", "6"]);
    kt(t, "t8", &["task", "act", "6", "清掉"]);
    kt(t, "t8", &["task", "act", "6", "1", "done", "--proof", "測過#1"]);
    let old: String = t.read(&f).lines().map(|l| l.split_once('\t').map_or(l.to_string(), |(_, r)| format!("1700000000\t{r}")) + "\n").collect();
    t.w(&f, old.replacen("\t\t\t清掉舊的暫存檔", "\tqa\tt8\t清掉舊的暫存檔", 1));
    let keep = kt(t, "", &["task", "list", "--autodone"]);
    t.w(&c.join("office.conf"), "boss=boss\n");
    let close = kt(t, "", &["task", "list", "--autodone"]);
    t.check("the patrol's own closing: not a card that lacks them; without brief=must it is, as before", !keep.has("自動收") && close.has("自動收"), &[&keep, &close]);
}
