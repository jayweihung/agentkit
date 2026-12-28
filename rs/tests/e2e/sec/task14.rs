//! #1362: changing the management roster alone does not transfer the previous actions.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use task_env::*;

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    t.hc_on();
    let roles = x.w.join("roles");
    t.w(&x.conf.join("office.conf"), "machine=here\napprovers=roles\nchannel.ops.agents=t7\nchannel.app.agents=t8\nchannel.app.repos=app\n");
    t.w(&roles, "root/t82 server-root ops\n");
    t.w(&x.conf.join("tabs/.far"), "far/t81\tserver-root\tstop\n");
    let f = x.card(1);
    let head = "1796000000\tnew\tdev\tt7\t查核\tops\n";
    t.w(&x.w.join("reply.txt"), "answer\n");
    for (action, took) in [("dev\tt7\t舊單\t|server-root", ""), ("dev\tt7\t舊單\t|server-root", "1796000000\ttake\tserver-root\troot/t82\t\t\n"), ("server-root\tfar/t81\t原格\t|", ""), ("dev\tt7\t原單\t|far/t81", "")] {
        t.w(&f, format!("{head}{took}1796000000\tact\t{action}\n1796000000\twait\tdev\tt7\task:t8\t1|\n"));
        x.log_clear();
        let reply = at(t, "t8", &["task", "say", "1", "已查核", "--answers", "1", "--page", "reply.txt"]);
        let log = t.hc_log().join("\n");
        let card = t.read(&f);
        t.check("#1362: reply, page and wait result kept without sending either to a replacement or back to the old tab",
            reply.rc == 0 && card.contains("\treply\t") && card.contains("\tpage\t") && card.contains("1|answered")
            && !log.lines().any(|l| l.starts_with("put ") || l.starts_with("send ")), &[&reply, &log, &card]);
    }
    t.w(&f, format!("{head}1796000000\ttake\tserver-root\troot/t82\t\t\n1796000000\tact\tdev\tt7\t舊單\t|server-root\n"));
    x.log_clear();
    let named = at(t, "t8", &["task", "say", "1", "指名", "--answers", "1", "--to", "server-root", "--page", "reply.txt"]);
    let owner = tk(t, &["say", "1", "使用者答覆", "--answers", "1", "--page", "reply.txt"]);
    let log = t.hc_log().join("\n");
    t.check("#1362: no named or default recipient bypasses a held answer",
        named.rc == 0 && owner.rc == 0 && !log.lines().any(|l| l.starts_with("put ") || l.starts_with("send ")), &[&named, &owner, &log]);
    t.w(&f, format!("{head}1796000000\tact\tdev\tt7\t普通\t|far/t85\n"));
    x.log_clear();
    let reply = at(t, "t8", &["task", "say", "1", "照常回覆", "--answers", "1", "--page", "reply.txt"]);
    let log = t.hc_log().join("\n");
    t.check("#1362: an addressed reply to an ordinary tab still delivers the page and the answer",
        reply.rc == 0 && log.contains("put far/t85 ") && log.contains(" far/t85 ") && log.contains("照常回覆"), &[&reply, &log]);

    let waits = "1796000000\twait\tdev\tt7\task:t8\t1|\n1796000000\twait\tdev\tt7\task:t8\t2|\n";
    t.w(&f, format!("{head}1796000000\tact\tdev\tt7\t普通\t|far/t85\n1796000000\tact\tdev\tt7\t舊單\t|server-root\n{waits}"));
    x.log_clear();
    let mixed = at(t, "t8", &["task", "say", "1", "同一份附件", "--answers", "1,2", "--page", "reply.txt"]);
    let log = t.hc_log().join("\n");
    let card = t.read(&f);
    t.check("#1362: a shared reply meets both waits without waking even the ordinary recipient",
        mixed.rc == 0 && card.contains("\treply\t") && card.contains("同一份附件") && card.contains("\tpage\t")
        && card.contains("1|answered") && card.contains("2|answered")
        && !log.lines().any(|l| l.starts_with("put ") || l.starts_with("send ")), &[&mixed, &log, &card]);

    t.w(&f, format!("{head}1796000000\tact\tdev\tt7\t原單\t|far/t81\n1796000000\twait\tdev\tt7\task:t8\t1|\n"));
    x.log_clear();
    let old = at(t, "t8", &["task", "say", "1", "原址答覆", "--answers", "1", "--to", "far/t81", "--page", "reply.txt"]);
    let log = t.hc_log().join("\n");
    let card = t.read(&f);
    t.check("#1362: naming the original management address keeps the reply, attachment and wait result",
        old.rc == 0 && card.contains("\treply\t") && card.contains("原址答覆") && card.contains("\tpage\t") && card.contains("1|answered")
        && !log.lines().any(|l| l.starts_with("put ") || l.starts_with("send ")), &[&old, &log, &card]);

    let base = format!("{head}1796000000\tact\tdev\tt7\t要 root：原單\t|t7\n");
    t.w(&roles, "root/t82 server-root ops\nroot/t83 server-root ops\n");
    t.w(&f, &base);
    let new = at(t, "t7", &["task", "act", "1", "要 root：查核", "--agent", "server-root"]);
    let give = at(t, "t7", &["task", "act", "1", "1", "--agent", "server-root"]);
    let every = at(t, "t7", &["task", "act", "1", "要 root：定期", "--agent", "server-root", "--every", "1h"]);
    t.check("#1362: no unique management tab, reject create, give and recurring without writing",
        [&new, &give, &every].iter().all(|o| o.rc != 0 && o.has("server-root")) && t.read(&f) == base, &[&new, &give, &every, &t.read(&f)]);

    t.w(&roles, "here/t82 server-root ops\n");
    t.w(&f, format!("{head}1796000000\tact\tdev\tt7\t原單\t|t82\n1796000000\tact\tserver-root\tt82\t原格開的\t|t7\n"));
    let done = at(t, "other/t82", &["task", "act", "1", "1", "done", "--proof", "核對原單 #1362"]);
    let drop = at(t, "other/t82", &["task", "act", "1", "2", "drop", "--why", "另一台同號不應收掉原單"]);
    t.check("#1362: another machine's same number is neither the local management recipient nor writer",
        done.has("別台的格只能標") && drop.has("別台的格只能標") && !t.read(&f).contains("\tactdone\t"), &[&done, &drop]);

    t.w(&x.conf.join("tabs/t8/tab.tsv"), "agent\tserver-root\n");
    t.w(&f, format!("{head}1796000000\tact\tdev\tt7\t原單\t|server-root\n"));
    let ask = at(t, "t8", &["pending", "add", "選一個", "--task", "1", "--id", "ask1362", "--choice", "甲", "--choice", "乙"]);
    let take = at(t, "t8", &["task", "take", "1"]);
    t.check("#1362: a role-only action is no invitation to take a card or ask there",
        take.has("還沒接") && ask.has("題沒掛"), &[&take, &ask]);

    t.w(&f, format!("{head}1796000000\tevery\tdev\tt7\t舊規則\t1h|server-root\n1796000001\tdone\tdev\tt7\t已收\t\n"));
    let patrol = t.kit(&["office", "patrol"]);
    let card = t.read(&f);
    t.check("#1362: held management rules alone do not reopen a closed card",
        patrol.rc == 0 && !card.contains("\tdoing\t") && !card.contains("照常每輪開") && card.contains("尚未確認交接"), &[&patrol, &card]);
}
