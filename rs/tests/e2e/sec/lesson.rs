//! kit task new: done cards like the new one's title, and what they said to do next time (#492 action 314); a sign-off said
//! on 3 cards or more is no lesson; a private card is told none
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
        "task new: a done card like it told with its lesson (once); a sign-off on 3 cards not; an unlike title and a private card told none",
        like.rc == 0
            && like.text().matches("以前類似的卡").count() == 1
            && like.text().contains("以前類似的卡 #1（Mac 截圖右下角縮圖拖不進格子）下次怎麼改：先重開 screencaptureui 再試")
            && !like.text().contains("站長驗收通過")
            && other.rc == 0
            && !other.text().contains("以前類似的卡")
            && quiet.rc == 0
            && !quiet.text().contains("以前類似的卡")
            && lead.rc == 0
            && lead.text().contains("以前類似的卡 #8（home-ci 編譯機磁碟滿了）下次怎麼改：先清 /dev/shm 的暫存"),
        &[&like, &other, &quiet, &lead],
    );
}
