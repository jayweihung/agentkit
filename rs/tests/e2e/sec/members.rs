//! kit task show --json's members (#731): who is on a card and what each does: who took it, who wrote on it, the actions'
//! people (an action given to an agent's name is that agent's tab), the meetings'; this machine's "<it>/tN" is "tN"
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use task_env::*;

/// a JSON array of numbers as "1,2"
fn ns(j: &J) -> String {
    j.arr().iter().map(|v| format!("{}", v.n())).collect::<Vec<_>>().join(",")
}

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    t.w(&x.conf.join("office.conf"), "machine=box\n");
    at(t, "t7", &["task", "new", "做一件事"]);
    at(t, "t7", &["task", "take", "1"]);
    at(t, "t7", &["task", "act", "1", "寫程式", "--agent", "dev"]);
    at(t, "t7", &["task", "act", "1", "審", "--agent", "t8"]);
    at(t, "t7", &["task", "act", "1", "別台的事", "--agent", "home/t2"]);
    at(t, "t7", &["task", "act", "1", "這台的事", "--agent", "box/t8"]);
    at(t, "t8", &["task", "act", "1", "2", "done", "--proof", "測過#1"]);
    at(t, "t7", &["task", "meet", "1", "--with", "t8", "分工"]);
    let o = tk(t, &["show", "1", "--json"]);
    let j = J::parse(&o.text());
    let m = j.at("members");
    let mt = j.at("meets").arr().len();
    let tabs: Vec<&str> = m.arr().iter().map(|v| v.at("tab").s()).collect();
    t.check(
        "task show --json members: the taker first (its agent, its open action given by agent name), then who wrote, then an action's other machine's tab; box/t8 is t8",
        tabs == ["t7", "t8", "home/t2"]
            && m.at("0.agent").is_s("dev")
            && m.at("0.took").t()
            && ns(m.at("0.open")) == "1"
            && m.at("1.agent").is_s("qa")
            && !m.at("1.took").t()
            && ns(m.at("1.open")) == "4"
            && ns(m.at("1.done")) == "2"
            && ns(m.at("1.meets")) == format!("{mt}")
            && m.at("2.agent").null()
            && ns(m.at("2.open")) == "3"
            && m.at("2.done").arr().is_empty(),
        &[&o],
    );
}
