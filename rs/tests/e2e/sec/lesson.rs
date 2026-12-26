//! kit task new: done cards like the new one's title, and what they said to do next time (#492 action 314); a sign-off said
//! on 3 cards or more is no lesson; a private card is told none. Also on the card, and when taken (#1257)
use crate::ctx::{Ctx, Out};

/// kit task ARGS as the owner, 2>&1
fn tk(t: &mut Ctx, a: &[&str]) -> Out {
    let a: Vec<&str> = ["task"].into_iter().chain(a.iter().copied()).collect();
    t.kit(&a)
}

pub fn run(t: &mut Ctx) {
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    let tkd = t.dir().join("lesson");
    let w = tkd.join("repo");
    std::fs::create_dir_all(&w).unwrap();
    t.git(&w, &["init", "-q"]);
    t.w(&tkd.join("conf/office.conf"), "boss=boss\n");
    t.env("AGENTKIT_CONFIG", tkd.join("conf"));
    t.cd(&w);

    tk(t, &["new", "Mac 截圖右下角縮圖拖不進格子（12/19 23:49 後）"]);
    tk(t, &["done", "1", "先重開 screencaptureui 再試", "--proof", "測過#1", "--all"]);
    for i in 2..=4 {
        let n = i.to_string();
        tk(t, &["new", &format!("截圖縮圖拖不進格子（第 {i} 次）")]);
        tk(t, &["done", &n, "站長驗收通過", "--proof", "測過#1", "--all"]);
    }
    let like = tk(t, &["new", "截圖縮圖又拖不進格子"]);
    let other = tk(t, &["new", "home-ci 編譯機卡住"]);
    let quiet = tk(t, &["new", "截圖縮圖拖不進格子", "--private"]);
    // an old title that starts with a bracket: told from after it (t1h on 5b202a3)
    tk(t, &["new", "（夜裡）home-ci 編譯機磁碟滿了"]);
    tk(t, &["done", "8", "先清 /dev/shm 的暫存", "--proof", "測過#1", "--all"]);
    let lead = tk(t, &["new", "home-ci 編譯機磁碟又滿了"]);
    t.check(
        "task new: at most 3 done cards like it told with their lesson; a sign-off on 3 cards is none; an unlike title and a private card told none",
        like.rc == 0
            && like.text().matches("以前類似的卡").count() == 3
            && like.text().contains("以前類似的卡 #1（Mac 截圖右下角縮圖拖不進格子）下次怎麼改：先重開 screencaptureui 再試")
            && like.text().contains("以前類似的卡 #4（截圖縮圖拖不進格子）沒寫下次怎麼改")
            && !like.text().contains("站長驗收通過")
            && other.rc == 0
            && !other.text().contains("以前類似的卡")
            && quiet.rc == 0
            && !quiet.text().contains("以前類似的卡")
            && lead.rc == 0
            && lead.text().contains("以前類似的卡 #8（home-ci 編譯機磁碟滿了）下次怎麼改：先清 /dev/shm 的暫存"),
        &[&like, &other, &quiet, &lead],
    );

    // (#1257) the same thing said in other words, its name in 「」; opened with --json: on the card, and told to who takes it
    tk(t, &["new", "左欄：新角色的格不該掉到「沒在頻道的格」（12/25 看到）"]);
    tk(t, &["done", "10", "先看角色清單讀到沒", "--proof", "測過#1", "--all"]);
    for x in ["改報表的欄位寬度", "夜間備份太慢", "手機鍵盤蓋住輸入框", "圖表顏色看不清楚", "匯出檔名有空白"] {
        tk(t, &["new", x]);
    }
    let made = tk(t, &["new", "重開後有些格掉出原本的頻道，跑到「沒在頻道的格」", "--json"]);
    let card = tk(t, &["show", "16"]);
    t.env("KIT_TAB", "t7");
    let take = tk(t, &["take", "16"]);
    t.unenv("KIT_TAB");
    let want = "以前類似的卡 #10（左欄：新角色的格不該掉到「沒在頻道的格」）下次怎麼改：先看角色清單讀到沒";
    t.check(
        "a card opened with --json: the done card like it (its name in 「」, few of the words) on the card, and told when taken",
        made.rc == 0 && card.text().contains(&format!("改之前先看當時怎麼修、為什麼又發生：{want}")) && take.rc == 0 && take.text().contains(want),
        &[&made, &card, &take],
    );

    // a done private card is never listed for others (t1h on f2d9ca2)
    tk(t, &["new", "體檢報告的紅字要看哪一科", "--private"]);
    tk(t, &["done", "17", "先掛家醫科再說", "--proof", "測過#1", "--all"]);
    let hid = tk(t, &["new", "體檢報告的紅字又要看哪一科"]);
    let hid_card = tk(t, &["show", "18"]);
    t.check(
        "a done private card like it: not listed, nor on the new card",
        hid.rc == 0 && hid.text().contains("#18") && !hid.text().contains("以前類似的卡") && hid_card.rc == 0 && !hid_card.text().contains("家醫科"),
        &[&hid, &hid_card],
    );
}
