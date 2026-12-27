//! What looks like a key, a password or an address of our own network, taken out of words that leave this office (#1278: what
//! kit talk see gives the assistant). Not the wall itself: what must not go is not given at all (a private card, a root cell,
//! a cell's screen); this is for what a cell wrote into a card without thinking. It errs to taking out: a long hash or an
//! e-mail address goes too. All rules look at the words as they were written; what any of them marks is 〔遮掉〕.

pub const MARK: &str = "〔遮掉〕";

/// a secret's name; its value is what follows it
const NAMES: [&str; 28] = [
    "password", "passwd", "passphrase", "passcode", "pwd", "secret", "token", "api_key", "api-key", "apikey", "api key", "access_key", "access-key", "accesskey", "private_key", "private-key", "privatekey",
    "credential", "authorization", "cookie", "session", "_key", "bearer", "basic", "key", "pass", "pw", "otp",
];
const NAMES_ZH: [&str; 11] = ["密碼", "口令", "金鑰", "密鑰", "私鑰", "鑰匙", "帳密", "通行碼", "驗證碼", "配對碼", "通關密語"];
/// of NAMES, the ones that are other words' parts (monkey, passed): only when they stand alone
const ALONE: [&str; 6] = ["bearer", "basic", "key", "pass", "pw", "otp"];
/// a sentence with one of these is about a password (near)
const ABOUT: [&str; 9] = ["password", "passwd", "passphrase", "passcode", "pwd", "pass", "pw", "pin", "otp"];
/// how keys begin (lower case) and how long one is at least
const HEADS: [(&str, usize); 21] = [
    ("qtk_", 8),
    ("sk-", 16), ("pk-", 16), ("rk-", 16), ("sk_", 12), ("github_pat_", 16), ("glpat-", 16), ("xoxb-", 12), ("xoxp-", 12), ("xoxa-", 12), ("xoxs-", 12), ("xapp-", 12), ("akia", 20), ("asia", 20), ("aiza", 30), ("ya29", 12),
    ("eyj", 20), ("age-secret-key-", 20), ("tskey-", 12), ("npm_", 16), ("hf_", 16),
];
const HOSTS: [&str; 8] = [".local", ".lan", ".internal", ".intranet", ".corp", ".home", ".home.arpa", ".localdomain"];

/// S on one line, what looks like a secret 〔遮掉〕
pub fn redact(s: &str) -> String {
    // (what is not seen is dropped, not made a space: it could cut a key in two)
    let c: Vec<char> = s.chars().map(|x| if matches!(x, '\t' | '\r' | '\n') { ' ' } else { x }).filter(|&x| !crate::sh::unseen(x)).collect();
    // full-width letters read as they look (，；（）！？ end a value: they stay); the same length, so a place in one is the place in the other
    let f: Vec<char> = c.iter().map(|&x| if ('\u{ff01}'..='\u{ff5e}').contains(&x) && !matches!(x, '，' | '；' | '（' | '）' | '！' | '？') { char::from_u32(x as u32 - 0xfee0).unwrap_or(x) } else { x }).collect();
    let low: Vec<char> = f.iter().map(char::to_ascii_lowercase).collect();
    let mut m = vec![false; c.len()];
    pem(&low, &mut m);
    urls(&low, &mut m);
    named(&low, &f, &mut m);
    near(&low, &mut m);
    commands(&low, &mut m);
    tokens(&f, &low, &mut m);
    addresses(&low, &mut m);
    let mut o = String::new();
    for (i, x) in c.iter().enumerate() {
        if !m[i] {
            o.push(*x);
        } else if i == 0 || !m[i - 1] {
            o.push_str(MARK);
        }
    }
    o
}
/// redact(S), then its first N characters (… when cut): a key cut in two would not be known for one
pub fn redact_cut(s: &str, n: usize) -> String {
    let r = redact(s);
    let r = r.trim();
    if r.chars().count() <= n { r.into() } else { r.chars().take(n.saturating_sub(1)).chain(['…']).collect() }
}

fn at(c: &[char], i: usize, w: &str) -> bool {
    w.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x))
}
fn len(w: &str) -> usize {
    w.chars().count()
}
fn mark(m: &mut [bool], a: usize, b: usize) {
    let b = b.min(m.len());
    m[a.min(b)..b].fill(true);
}
/// each run of characters OK takes: (its start, its end)
fn runs(c: &[char], ok: impl Fn(char) -> bool) -> Vec<(usize, usize)> {
    let (mut v, mut st) = (Vec::new(), None);
    for i in 0..=c.len() {
        match (c.get(i).is_some_and(|&x| ok(x)), st) {
            (true, None) => st = Some(i),
            (false, Some(a)) => {
                v.push((a, i));
                st = None;
            }
            _ => {}
        }
    }
    v
}

/// -----BEGIN … PRIVATE KEY----- to its END, or all that is left
fn pem(c: &[char], m: &mut [bool]) {
    let mut i = 0;
    while i < c.len() {
        if at(c, i, "-----begin") {
            let e = (i + 10..c.len()).find(|&j| at(c, j, "-----end")).map_or(c.len(), |j| (j + 8..c.len()).find(|&k| at(c, k, "-----")).map_or(c.len(), |k| k + 5));
            mark(m, i, e);
            i = e;
        }
        i += 1;
    }
}

/// a link's name:password@, and what comes after its ? and #
fn urls(c: &[char], m: &mut [bool]) {
    for i in (0..c.len()).filter(|&i| at(c, i, "://")) {
        let end = (i + 3..c.len()).find(|&j| !c[j].is_ascii_graphic() || matches!(c[j], '"' | '\'' | '<' | '>' | '`')).unwrap_or(c.len());
        let host = (i + 3..end).find(|&j| matches!(c[j], '/' | '?' | '#')).unwrap_or(end);
        if let Some(a) = (i + 3..host).rfind(|&j| c[j] == '@') {
            mark(m, i + 3, a);
        }
        if let Some(q) = (host..end).find(|&j| c[j] == '?' || c[j] == '#' && c[j..end].contains(&'=')) {
            mark(m, q + 1, end);
        }
    }
}

fn stops(x: char) -> bool {
    x.is_whitespace() || matches!(x, '"' | '\'' | '`' | '<' | '>' | '，' | '。' | '；' | '、' | '）' | '」' | '』' | '！' | '？' | '：')
}
/// the value after a secret's name: password=…, "token": "…", --secret …, Authorization: Bearer …, 密碼是 …
fn named(c: &[char], f: &[char], m: &mut [bool]) {
    let zh = NAMES.len();
    for i in 0..c.len() {
        let Some((k, w)) = NAMES.iter().chain(&NAMES_ZH).enumerate().find(|(_, w)| at(c, i, w)) else { continue };
        let alone = ALONE.contains(w);
        let mut j = i + len(w);
        if alone && (i > 0 && c[i - 1].is_ascii_alphanumeric() || c.get(j).is_some_and(char::is_ascii_alphanumeric)) {
            continue;
        }
        // the rest of the name: TOKEN_FILE, passwords, secretKey
        if k < zh && !alone {
            let e = (j..c.len()).find(|&x| !(c[x].is_ascii_alphanumeric() || matches!(c[x], '_' | '-'))).unwrap_or(c.len());
            if e - j > 24 {
                continue;
            }
            j = e;
        }
        let word = j;
        let skip = |mut j: usize, also: &[char]| {
            while c.get(j).is_some_and(|x| x.is_whitespace() || matches!(x, '"' | '\'' | '`' | '*' | '「' | '『') || also.contains(x)) {
                j += 1;
            }
            j
        };
        j = skip(j, &[')', ']', '」', '』', '）']);
        // (what tells its value from its name)
        let mut sep = false;
        while let Some(&x) = c.get(j) {
            if matches!(x, '=' | ':' | '：' | '＝' | '是' | '為') || (sep && x == '>') {
                sep = true;
                j = skip(j + 1, &[]);
            } else {
                break;
            }
        }
        let flag = !sep && k < zh && {
            let a = (0..i).rfind(|&x| !(c[x].is_ascii_alphanumeric() || matches!(c[x], '_' | '-'))).map_or(0, |x| x + 1);
            at(c, a, "--") && c.get(word).is_some_and(|x| x.is_whitespace())
        };
        if !sep && !flag && k < zh && j == word {
            continue;
        }
        let mut st = j;
        for h in ["bearer ", "basic ", "token "] {
            if at(c, j, h) {
                j = skip(j + len(h), &[]);
            }
        }
        // (in quotes: to the closing one)
        let q = (j > 0).then(|| c[j - 1]).filter(|x| matches!(x, '"' | '\'' | '`'));
        let end = |j: usize| (j..c.len()).find(|&x| stops(c[x]) || *w == "cookie" && c[x] == ';').unwrap_or(c.len());
        let mut e = q.and_then(|q| (j..c.len()).find(|&x| c[x] == q)).unwrap_or_else(|| end(j));
        let v = &f[j.min(e)..e];
        let digit = v.iter().any(char::is_ascii_digit);
        let ascii = v.first().is_some_and(char::is_ascii_graphic);
        let secret = match (sep, flag) {
            _ if v.is_empty() => false,
            (true, _) => ascii || digit,
            (_, true) => ascii && v[0] != '-',
            // "token abc123", 「密碼abc123」: only what does not read as a word or a small number
            _ => v.len() >= 6 && ascii && digit,
        };
        if !secret {
            continue;
        }
        // (a cookie: each a=b after a ; too)
        if *w == "cookie" {
            while c.get(e) == Some(&';') {
                let a = skip(e + 1, &[]);
                let b = end(a);
                if !c[a..b].contains(&'=') {
                    break;
                }
                e = b;
            }
        }
        st = st.min(j);
        mark(m, st, e);
    }
}

/// a sentence that says password, 密碼, …: what may be one after it, to the sentence's end: 密碼改成 …, the password is …,
/// 密碼（新的）是 …, PIN 碼 4821. Too much is taken out rather than too little
fn near(c: &[char], m: &mut [bool]) {
    let word = |i: usize| c.get(i).is_some_and(char::is_ascii_alphanumeric);
    let mut from = 0;
    while let Some((i, w)) = (from..c.len()).find_map(|i| ABOUT.iter().filter(|w| (i == 0 || !word(i - 1)) && !word(i + len(w))).chain(&NAMES_ZH).find(|w| at(c, i, w)).map(|w| (i, *w))) {
        let j = i + len(w);
        let end = (j..c.len()).find(|&x| matches!(c[x], '。' | '！' | '？') || matches!(c[x], '.' | '!' | '?') && c.get(x + 1).is_some_and(|y| y.is_whitespace())).unwrap_or(c.len());
        from = end;
        // (after 改成, 是, is, to: every latin word up to the next that is not one: a pass phrase has more than one)
        let mut told = w == "帳密";
        for (a, b) in runs(&c[..end], |x| x.is_ascii_graphic()).into_iter().filter(|r| r.1 > j) {
            // (the word in a link: urls has it)
            if a < i && (a..i).any(|x| at(c, x, "://")) {
                continue;
            }
            // (password=…: the = stays)
            let a = (a.max(j)..b).find(|&x| !matches!(c[x], ':' | '=') || c.get(x + 1) == Some(&'>')).unwrap_or(b);
            let before = c[j..a].iter().rev().find(|x| !(x.is_whitespace() || matches!(x, '「' | '『' | '（')));
            let said = matches!(before, Some('是' | '為' | '成' | '用' | ':' | '='));
            told = w == "帳密" || said || told && c[..a].iter().rev().find(|x| !x.is_whitespace()).is_some_and(char::is_ascii_graphic);
            let v: String = c[a..b].iter().collect();
            if !told && matches!(&*v, "is" | "was" | "to" | "=" | ":" | "->" | "=>") {
                told = true;
                continue;
            }
            // (#1278, 3 次 are no password)
            let n = v.bytes().filter(u8::is_ascii_digit).count();
            let small = n < 4 && n == v.trim_matches(|x: char| x.is_ascii_punctuation()).len() || v.strip_prefix('#').is_some_and(|x| x.bytes().all(|d| d.is_ascii_digit()));
            if v.bytes().any(|x| x.is_ascii_alphanumeric()) && (told || n > 0 && !small) {
                mark(m, a, b);
            }
        }
    }
}

/// a password given to a command: curl -u name:…, mysql -p…, sshpass -p …
fn commands(c: &[char], m: &mut [bool]) {
    let ws = runs(c, |x| !x.is_whitespace());
    let mut db = false;
    let mut ssh = false;
    for (k, &(a, b)) in ws.iter().enumerate() {
        let w: String = c[a..b].iter().collect();
        let name = w.rsplit('/').next().unwrap_or("");
        db |= ["mysql", "mysqldump", "mysqladmin", "mariadb", "mariadb-dump"].iter().any(|x| name.ends_with(x));
        ssh |= name.ends_with("sshpass");
        let next = ws.get(k + 1);
        let colon = |a: usize, b: usize| (a..b).find(|&x| c[x] == ':').map(|x| x + 1);
        if matches!(&*w, "-u" | "--user" | "--proxy-user") {
            if let Some((x, e)) = next.and_then(|n| colon(n.0, n.1).map(|x| (x, n.1))) {
                mark(m, x, e);
            }
        } else if w.starts_with("-u") || w.starts_with("--user=") {
            if let Some(x) = colon(a, b) {
                mark(m, x, b);
            }
        } else if (db || ssh) && w.starts_with("-p") && b - a > 2 {
            mark(m, a + 2, b);
        } else if ssh && w == "-p" {
            if let Some(n) = next {
                mark(m, n.0, n.1);
            }
        }
    }
}

/// what looks like a key wherever it stands
fn tokens(f: &[char], low: &[char], m: &mut [bool]) {
    let mixed = |v: &[char]| v.iter().any(char::is_ascii_digit) && v.iter().any(char::is_ascii_uppercase) && v.iter().any(char::is_ascii_lowercase);
    let digits = |v: &[char]| v.iter().filter(|x| x.is_ascii_digit()).count();
    for (a, b) in runs(f, |x| x.is_ascii_alphanumeric() || matches!(x, '_' | '-')) {
        let (v, l) = (&f[a..b], &low[a..b]);
        // (a known head also after a - or _ : my-sk-…, OPENAI_sk-…)
        for i in (0..v.len()).filter(|&i| i == 0 || !v[i - 1].is_ascii_alphanumeric()) {
            if HEADS.iter().any(|(h, n)| at(l, i, h) && l.len() - i >= *n && (*h == "qtk_" || l[i..].iter().any(char::is_ascii_digit))) {
                // (a JWT's other parts, ya29.…: the dots too)
                let e = (a + i..f.len()).find(|&x| !(f[x].is_ascii_alphanumeric() || matches!(f[x], '_' | '-' | '.'))).unwrap_or(f.len());
                mark(m, a + i, e);
            }
        }
        // ghp_…, xyz_… : a short head, then 16 or more in one piece
        if let Some(u) = l.iter().position(|&x| x == '_').filter(|u| (2..=6).contains(u) && l[..*u].iter().all(char::is_ascii_lowercase)) {
            let t = &v[u + 1..];
            let n = t.iter().take_while(|x| x.is_ascii_alphanumeric()).count();
            if n >= 16 && t[..n].iter().any(|x| x.is_ascii_digit() || x.is_ascii_uppercase()) {
                mark(m, a, b);
            }
        }
        if v.len() >= 32 && mixed(v) && v.iter().filter(|x| matches!(x, '_' | '-')).count() * 8 <= v.len() {
            mark(m, a, b);
        }
        // a hash or a UUID, its - left out
        let hex: Vec<char> = l.iter().copied().filter(|&x| x != '-').collect();
        if hex.len() >= 32 && hex.iter().all(char::is_ascii_hexdigit) {
            mark(m, a, b);
        }
    }
    for (a, b) in runs(f, |x| x.is_ascii_alphanumeric()) {
        let v = &f[a..b];
        if v.len() >= 24 && (mixed(v) || digits(v) >= 4 && digits(v) < v.len()) || v.len() >= 32 && v.iter().all(char::is_ascii_hexdigit) {
            mark(m, a, b);
        }
        // a network card's address without its colons
        if v.len() == 12 && v.iter().all(char::is_ascii_hexdigit) && (1..12).contains(&digits(v)) {
            mark(m, a, b);
        }
    }
    // base64 with its / and + : one of its pieces has to look like one, or it is a path
    for (a, b) in runs(f, |x| x.is_ascii_alphanumeric() || matches!(x, '/' | '+' | '=')) {
        let v = &f[a..b];
        if v.len() >= 32 && mixed(v) && v.split(|&x| x == '/').any(|p| p.len() >= 14 && mixed(p)) {
            mark(m, a, b);
        }
    }
}

/// addresses: IPv4, IPv6, a network card's, a host only our network knows, an e-mail's
fn addresses(c: &[char], m: &mut [bool]) {
    for (a, b) in runs(c, |x| x.is_ascii_digit() || matches!(x, '.' | 'x' | '*')) {
        let s: String = c[a..b].iter().collect();
        let t = s.trim_matches('.');
        let p: Vec<&str> = t.split('.').collect();
        // (192.168.50.x too)
        if p.len() == 4 && p.iter().enumerate().all(|(i, x)| x.len() <= 3 && x.parse::<u16>().is_ok_and(|n| n < 256) || i > 1 && !x.is_empty() && x.bytes().all(|d| matches!(d, b'x' | b'*'))) {
            mark(m, a + s.find(t).unwrap_or(0), a + s.find(t).unwrap_or(0) + t.len());
        }
    }
    for (a, b) in runs(c, |x| x.is_ascii_alphanumeric() || matches!(x, ':' | '.' | '-')) {
        // (a run may end with a colon or a dot of the sentence, or have a word before: 位址:fe80::1)
        let s: String = c[a..b].iter().collect();
        let t = s.trim_end_matches(['.', '-']);
        let v6 = |x: &str| x.matches(':').count() >= 2 && x.contains(|d: char| d.is_ascii_digit()) && x.parse::<std::net::Ipv6Addr>().is_ok();
        if v6(t) || t.strip_suffix(':').is_some_and(v6) {
            mark(m, a, a + t.len());
        }
        for sep in [':', '-'] {
            let p: Vec<&str> = t.split(sep).collect();
            if p.len() == 6 && p.iter().all(|x| x.len() == 2 && x.bytes().all(|d| d.is_ascii_hexdigit())) {
                mark(m, a, a + t.len());
            }
        }
    }
    for (a, b) in runs(c, |x| x.is_ascii_alphanumeric() || matches!(x, '.' | '-' | '_')) {
        let s: String = c[a..b].iter().collect();
        let t = s.trim_end_matches(['.', '-']);
        // (a mesh network's names too: machine.network.<two letters>.net)
        let p: Vec<&str> = t.split('.').collect();
        let mesh = p.len() >= 4 && p[p.len() - 1] == "net" && p[p.len() - 2].len() == 2;
        if mesh || HOSTS.iter().any(|h| t.strip_suffix(h).is_some_and(|x| x.starts_with(|d: char| d.is_ascii_alphanumeric()))) || t == "localhost" && c.get(b) == Some(&':') {
            mark(m, a, a + t.len());
        }
        // name@host.tld
        if a > 0 && c[a - 1] == '@' {
            let n = (0..a - 1).rfind(|&x| !(c[x].is_ascii_alphanumeric() || matches!(c[x], '.' | '-' | '_' | '+'))).map_or(0, |x| x + 1);
            let tld = t.rsplit_once('.').is_some_and(|(_, x)| x.len() >= 2 && x.bytes().all(|d| d.is_ascii_alphabetic()));
            // (a link's name:password@ is out already, its host may stay)
            if n < a - 1 && tld && !m[a - 2] {
                mark(m, n, a + t.len());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_out() {
        for (s, want) in [
            ("密碼是 hunter2，別外傳", "密碼是 〔遮掉〕，別外傳"),
            ("密碼：Zq9!x7#p", "密碼：〔遮掉〕"),
            ("密碼abc123 可以登入", "密碼〔遮掉〕 可以登入"),
            ("password=correct-horse", "password=〔遮掉〕"),
            ("跑 login --password horse --user bob", "跑 login --password 〔遮掉〕 --user bob"),
            ("{\"api_key\": \"a b c\", \"n\": 3}", "{\"api_key\": \"〔遮掉〕\", \"n\": 3}"),
            ("AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI", "AWS_SECRET_ACCESS_KEY=〔遮掉〕"),
            ("Authorization: Bearer abc.def-ghi", "Authorization: 〔遮掉〕"),
            ("標頭帶 Bearer abcd1234 就好", "標頭帶 Bearer 〔遮掉〕 就好"),
            ("Cookie: sid=abc; theme=dark 然後", "Cookie: 〔遮掉〕 然後"),
            ("ｐａｓｓｗｏｒｄ＝ｈｕｎｔｅｒ２", "ｐａｓｓｗｏｒｄ＝〔遮掉〕"),
            ("鑰匙 sk-ant-api03-abcdefghij 收好", "鑰匙 〔遮掉〕 收好"),
            ("ghp_16C7e42F292c6912E7710c83", "〔遮掉〕"),
            ("sk-an\u{200b}t-api03-abcdefghij", "〔遮掉〕"),
            ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abc_DEF-1", "〔遮掉〕"),
            ("id 123e4567-e89b-12d3-a456-426614174000", "id 〔遮掉〕"),
            ("k3j9x7q2m5n8b1v4c6z0a9s8 這串", "〔遮掉〕 這串"),
            ("Zm9vYmFy/QmF6cXV4MTIz+NDU2Nzg5MGFiYw==", "〔遮掉〕"),
            ("看 https://bob:pw@example.com/a?token=1&b=2 這頁", "看 https://〔遮掉〕@example.com/a?〔遮掉〕 這頁"),
            ("https://example.com/cb#access=1", "https://example.com/cb#〔遮掉〕"),
            ("在 192.168.1.20:8080 上", "在 〔遮掉〕:8080 上"),
            ("fe80::1c2b:3 和 aa:bb:cc:00:11:22", "〔遮掉〕 和 〔遮掉〕"),
            ("連 nas.local 或 box.tail1234.ab.net。", "連 〔遮掉〕 或 〔遮掉〕。"),
            ("開 http://localhost:8765/x", "開 http://〔遮掉〕:8765/x"),
            ("寄給 bob.lee@example.com", "寄給 〔遮掉〕"),
            ("密碼改成 horse7", "密碼改成 〔遮掉〕"),
            ("密碼換成 horse，記得", "密碼換成 〔遮掉〕，記得"),
            ("密碼設為 horse", "密碼設為 〔遮掉〕"),
            ("密碼就是 horse", "密碼就是 〔遮掉〕"),
            ("新密碼用 horse", "新密碼用 〔遮掉〕"),
            ("密碼（新的）是 horse", "密碼（新的）是 〔遮掉〕"),
            ("密碼改了，新的在這 horse7", "密碼改了，新的在這 〔遮掉〕"),
            ("鑰匙是 horse", "鑰匙是 〔遮掉〕"),
            ("私鑰 horse7battery", "私鑰 〔遮掉〕"),
            ("帳密 bob / horse", "帳密 〔遮掉〕 / 〔遮掉〕"),
            ("PIN 碼 4821", "PIN 碼 〔遮掉〕"),
            ("PIN: 4821", "PIN: 〔遮掉〕"),
            ("OTP 482113", "OTP 〔遮掉〕"),
            ("the password is horse", "the password is 〔遮掉〕"),
            ("password changed to horse", "password changed to 〔遮掉〕"),
            ("password is correct horse battery", "password is 〔遮掉〕 〔遮掉〕 〔遮掉〕"),
            ("key: horse", "key: 〔遮掉〕"),
            ("export KEY=horse", "export KEY=〔遮掉〕"),
            ("pass=horse", "pass=〔遮掉〕"),
            ("pw: horse", "pw: 〔遮掉〕"),
            ("curl -u bob:horse https://example.com/a", "curl -u bob:〔遮掉〕 https://example.com/a"),
            ("mysql -u bob -phorse db", "mysql -u bob -p〔遮掉〕 db"),
            ("sshpass -p horse ssh box", "sshpass -p 〔遮掉〕 ssh box"),
            ("password=ab,cd12", "password=〔遮掉〕"),
            ("密碼：ab)cd12", "密碼：〔遮掉〕"),
            ("用 qtk_abcdefgh 連", "用 〔遮掉〕 連"),
            ("金鑰是qtk_abcdefgh，收好", "金鑰是〔遮掉〕，收好"),
            ("這把qtk_abcdefgh收好", "這把〔遮掉〕收好"),
            ("在10.1.2.3:8765上", "在〔遮掉〕:8765上"),
            ("連nas.local就好", "連〔遮掉〕就好"),
            ("在 192.168.50.x 那段，網卡 aabbcc001122", "在 〔遮掉〕 那段，網卡 〔遮掉〕"),
            ("-----BEGIN RSA KEY----- MIIB x -----END RSA KEY----- 之後", "〔遮掉〕 之後"),
            ("-----BEGIN OPENSSH KEY-----\nb3Blbn", "〔遮掉〕"),
        ] {
            assert_eq!(redact(s), want, "{s}");
        }
    }

    #[test]
    fn left_alone() {
        for s in [
            "agentkit@6a7987a 推上去了，0.32.57 在 12:34:56 出版",
            "2026-12-27T17:20:00 那次，#1278 行動 9",
            "用 sh::addr_here 和 std::net::Ipv6Addr",
            "金鑰由 App 本體拿著，token 不寫進 log",
            "放在 /Users/bob/agents/t12/wt/tab-wake/rs/src/task_w/patrol.rs",
            "~/.local/bin/kit 和 settings.local.json",
            "https://example.com/docs/page#top 看這段",
            "box/t8、far/t4 都看過",
            "這個 session 做完，basic 的功能都有",
            "token 用了 1200 個",
            "密碼錯了 3 次就鎖住（#1278 第 24 條）",
            "docker 開 -p 8080:80，測試 pass 9 題",
            "按 key 那一欄排，mapping 跟 monkey 都不動",
            "開始 1227174500 那次",
            "1227-1540-1278-說明頁.html",
        ] {
            assert_eq!(redact(s), s);
        }
    }

    /// our own keys however they come out: letters only, a - or _ anywhere
    #[test]
    fn own_keys() {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut r = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..20000 {
            let k: String = (0..43)
                .map(|_| {
                    r ^= r << 13;
                    r ^= r >> 7;
                    r ^= r << 17;
                    A[(r >> 40) as usize % 64] as char
                })
                .collect();
            assert_eq!(redact(&format!("新的 qtk_{k} 收好")), "新的 〔遮掉〕 收好", "{k}");
        }
    }

    #[test]
    fn cut_after() {
        // (cut first, the head of the key would be left, too short to be known)
        assert_eq!(redact_cut("鑰匙 ghp_16C7e42F292c6912E7710c83 收好", 12), "鑰匙 〔遮掉〕 收好");
        assert_eq!(redact_cut("一二三四五六", 4), "一二三…");
    }
}
