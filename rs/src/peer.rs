//! HC_PEER (#297): another machine ran this kit through its core (hc exec). core sets HC_PEER=<that machine>, which the caller
//! cannot, and passes on only the env names its [peers.X] env lists. Before anything here reads them: kit's other KIT_* out, the
//! caller is one of that machine's tabs (KIT_TAB <peer>/…), and no flag runs a command, opens or reads a file of this machine.
//! (Its answers count as the terminal's: pend_ans.rs pend_from.)

/// the KIT_* a far call sends (task_w/far.rs), and Windows kit.cmd's KIT_RS_PS1 (set by kit.cmd here after anything sent: where
/// kit's lib\ is); every other one is this machine's own business
const KEEP: [&str; 6] = ["KIT_TASKS_HERE", "KIT_SHOT_IN", "KIT_TAB", "KIT_AGENT", "KIT_TAB_TASK", "KIT_RS_PS1"];

/// HC_PEER set: the env made safe and ARGS checked; Err: why it is refused, in plain words
pub fn guard(args: &[Vec<u8>]) -> Result<(), String> {
    let Some(peer) = std::env::var_os("HC_PEER").filter(|v| !v.is_empty()) else { return Ok(()) };
    let peer = String::from_utf8_lossy(peer.as_encoded_bytes()).into_owned();
    // (a machine name as page_arg reads one in <machine>:<path>)
    if !peer.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
        return Err(format!("HC_PEER 不是機器名稱（{peer}），不做"));
    }
    let drop: Vec<_> = std::env::vars_os().map(|(k, _)| k).filter(|k| k.to_string_lossy().to_ascii_uppercase().starts_with("KIT_") && !KEEP.iter().any(|x| k.to_string_lossy().eq_ignore_ascii_case(x))).collect();
    for k in drop {
        std::env::remove_var(k);
    }
    // the cards are here (no hop on to a third machine)
    std::env::set_var("KIT_TASKS_HERE", "1");
    // (KIT_SHOT_IN not forced: with it a --page <peer>:<path> reads stdin, which a call without hc exec -i may never close)
    let shot_in = std::env::var_os("KIT_SHOT_IN").is_some_and(|v| v == "1");
    let (tab_pre, path_pre) = (format!("{peer}/"), format!("{peer}:"));
    let tab = std::env::var_os("KIT_TAB").unwrap_or_default();
    if !tab.is_empty() && !tab.as_encoded_bytes().starts_with(tab_pre.as_bytes()) {
        return Err(format!("{peer} 叫的 kit 只能是 {peer} 的格（KIT_TAB={}）：不能用別台的格的名義寫卡、答題", tab.to_string_lossy()));
    }
    for (i, a) in args.iter().enumerate() {
        // (--x=v too, though kit reads only --x v: whatever reads it later)
        let (f, v) = match a.iter().position(|&c| c == b'=').filter(|_| a.starts_with(b"--")) {
            Some(k) => (&a[..k], Some(&a[k + 1..])),
            None => (&a[..], args.get(i + 1).map(|x| x.as_slice())),
        };
        let v = v.unwrap_or_default();
        let why = match f {
            b"--check" => "--check 會在這台用 sh 跑那段指令；別台叫的 kit 不在這台跑指令（要偵測做好了沒，在你那台自己檢查再 kit pending done）",
            b"--pid" => "--pid 是這台的程式號碼，別台叫的用不到",
            b"--shot" if !shot_in => "--shot 只收跟著送來的圖（KIT_SHOT_IN=1，內容在 stdin）；這台的檔不讓別台叫的 kit 指定",
            b"--file" | b"--read" => "--file、--read 會讀這台的檔或 repo；別台叫的 kit 只收它自己送來的內容（在你那台算好再送）",
            b"--page" | b"--open" if !(v.starts_with(b"http://") || v.starts_with(b"https://") || (v.starts_with(path_pre.as_bytes()) && v.len() > path_pre.len())) => {
                return Err(format!("{} 只收網址或 {path_pre}<路徑>（你那台的檔，內容跟著送來）：這台的檔不讓別台叫的 kit 指定（{}）", String::from_utf8_lossy(f), String::from_utf8_lossy(v)));
            }
            b"--in" | b"--tab" if !(v.starts_with(tab_pre.as_bytes()) && v.len() > tab_pre.len()) => {
                return Err(format!("{} 只能是 {tab_pre}<格>：{peer} 叫的 kit 不能指定別台的格（{}）", String::from_utf8_lossy(f), String::from_utf8_lossy(v)));
            }
            _ => continue,
        };
        return Err(why.to_string());
    }
    Ok(())
}
