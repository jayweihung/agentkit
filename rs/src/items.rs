//! What kit sync and the commands around it read (unix/kit's): the sources' items (available, required_items, wanted,
//! find_item, item_path), state.tsv (state_get, state_list, state_set, state_del) and the newest kit the sources ask for
//! (wanted_version). On check::Ck: its yget says yaml.awk's errors (in err) as bash's does, each time.
use crate::card::B;
use crate::check::{glob, is_file, Ck};
use std::path::PathBuf;

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn uniq(v: Vec<B>, nf: bool) -> Vec<B> {
    // awk '[NF &&] !seen[$0]++'
    let mut o: Vec<B> = Vec::new();
    for x in v {
        if nf && !x.iter().any(|&c| !matches!(c, b' ' | b'\t' | b'\n')) {
            continue;
        }
        if !o.contains(&x) {
            o.push(x);
        }
    }
    o
}

/// item_path DIR KIND NAME
pub fn item_path(d: &[u8], k: &[u8], n: &[u8]) -> Option<B> {
    let (a, b): (&[u8], &[u8]) = match k {
        b"rule" => (b"/rules/", b".md"),
        b"skill" => (b"/skills/", b"/SKILL.md"),
        b"mcp" => (b"/mcp/", b".yaml"),
        b"agent" => (b"/agents/", b".md"),
        b"plugin" => (b"/plugins/", b"/.claude-plugin/plugin.json"),
        _ => return None,
    };
    Some(cat(&[d, a, n, b]))
}

impl Ck {
    /// available : every kind:name in every source, once
    pub fn available(&mut self) -> R<Vec<B>> {
        let mut v = Vec::new();
        for d in self.src_dirs()? {
            let base = |f: &[u8], cut: usize| f[..f.len() - cut].rsplit(|&c| c == b'/').next().unwrap_or(b"").to_vec();
            for f in glob(&d, "rules", ".md", "") {
                if is_file(&f) {
                    v.push(cat(&[b"rule:", &base(&f, 3)]));
                }
            }
            for f in glob(&d, "skills", "", "/SKILL.md") {
                if is_file(&f) {
                    v.push(cat(&[b"skill:", &base(&f, 9)]));
                }
            }
            for f in glob(&d, "mcp", ".yaml", "") {
                if is_file(&f) {
                    v.push(cat(&[b"mcp:", &base(&f, 5)]));
                }
            }
            for f in glob(&d, "agents", ".md", "") {
                if is_file(&f) {
                    v.push(cat(&[b"agent:", &base(&f, 3)]));
                }
            }
            for f in glob(&d, "plugins", "", "/.claude-plugin/plugin.json") {
                if is_file(&f) {
                    v.push(cat(&[b"plugin:", &base(&f, 27)]));
                }
            }
        }
        Ok(uniq(v, false))
    }
    /// required_items : each source's kit.yaml required.<kind>s, kind:name
    pub fn required_items(&mut self) -> R<Vec<B>> {
        let mut v = Vec::new();
        for d in self.src_dirs()? {
            let ky = cat(&[&d, b"/kit.yaml"]);
            for k in ["rule", "skill", "mcp", "plugin"] {
                for x in self.yget(&ky, format!("required.{k}s").as_bytes()) {
                    v.push(cat(&[k.as_bytes(), b":", &x]));
                }
            }
        }
        Ok(uniq(v, true))
    }
    /// wanted : required, and added but not removed
    pub fn wanted(&mut self) -> R<Vec<B>> {
        let mut v = self.required_items()?;
        let m = self.machine.as_os_str().as_encoded_bytes().to_vec();
        let added = self.yget(&m, b"added");
        let removed = self.yget(&m, b"removed");
        v.extend(added.into_iter().filter(|x| !removed.contains(x) && x != b"##none##"));
        Ok(uniq(v, true))
    }
    /// find_item KIND NAME : the item's file in the first source that has it
    pub fn find_item(&mut self, k: &[u8], n: &[u8]) -> R<Option<B>> {
        if name_out(n) {
            return Ok(None); // (a name that reaches out of the kind's folder: none, as bash's find_item)
        }
        for d in self.src_dirs()? {
            let Some(p) = item_path(&d, k, n) else { return Ok(None) };
            if is_file(&p) {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }
    /// wanted_version : the newest kit_version the sources ask for, when newer than this kit (VER)
    pub fn wanted_version(&mut self, have: &[u8]) -> R<B> {
        fn num(v: &[u8]) -> Option<String> {
            let v = &v[..v.iter().position(|&c| c == b'+').unwrap_or(v.len())];
            let p: Vec<&[u8]> = v.split(|&c| c == b'.').collect();
            if p.len() > 3 || p.iter().any(|x| x.is_empty() || !x.iter().all(u8::is_ascii_digit)) {
                return None;
            }
            let g = |i: usize| p.get(i).map_or(0u128, |x| std::str::from_utf8(x).unwrap_or("0").parse::<u128>().unwrap_or(0));
            Some(format!("{:09}{:09}{:09}", g(0), g(1), g(2)))
        }
        let mut ls = Vec::new();
        for d in self.src_dirs()? {
            ls.extend(self.yget(&cat(&[&d, b"/kit.yaml"]), b"kit_version"));
        }
        let Some(mut best) = num(have) else { return Ok(B::new()) };
        let mut need = B::new();
        for l in ls {
            if let Some(n) = num(&l) {
                if n > best {
                    best = n;
                    need = l;
                }
            }
        }
        Ok(need)
    }
}

/// state.tsv ("kind TAB name TAB value" lines)
pub struct State(pub PathBuf);
impl State {
    pub fn from_conf(conf: &std::path::Path) -> State {
        State(conf.join("state.tsv"))
    }
    fn rows(&self) -> B {
        crate::nf::read(&self.0).unwrap_or_default()
    }
    /// state_get KIND NAME : the first such line's value (its third field)
    pub fn get(&self, k: &[u8], n: &[u8]) -> B {
        let d = self.rows();
        for l in crate::sh::lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f[0] == k && f.get(1).copied().unwrap_or(b"") == n {
                return f.get(2).map(|x| x.to_vec()).unwrap_or_default();
            }
        }
        B::new()
    }
    /// state_list KIND : the names
    pub fn list(&self, k: &[u8]) -> Vec<B> {
        let d = self.rows();
        crate::sh::lines(&d).filter_map(|l| {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            (f[0] == k).then(|| f.get(1).map(|x| x.to_vec()).unwrap_or_default())
        }).collect()
    }
    /// state_set KIND NAME [VALUE] (None: the line out, as state_set with two words), state_del: nothing when there is no file
    pub fn set(&self, k: &[u8], n: &[u8], v: Option<&[u8]>) -> bool {
        if let Some(d) = self.0.parent() {
            let _ = crate::nf::create_dir_all(d);
        }
        let d = self.rows();
        let mut o = B::new();
        for l in crate::sh::lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f[0] == k && f.get(1).copied().unwrap_or(b"") == n {
                continue;
            }
            o.extend_from_slice(l);
            o.push(b'\n');
        }
        if let Some(v) = v {
            o.extend_from_slice(&cat(&[k, b"\t", n, b"\t", v, b"\n"]));
        }
        self.put(&o)
    }
    /// the whole of state.tsv: a temporary file renamed onto it
    pub fn put(&self, o: &[u8]) -> bool {
        crate::sync_files::clear_tmp(&self.0, b".rs");
        let t = PathBuf::from(format!("{}.rs{}", self.0.display(), std::process::id()));
        let ok = crate::nf::write(&t, o).is_ok() && crate::nf::rename(&t, &self.0).is_ok();
        if ok {
            crate::sync_files::wrote();
        }
        ok
    }
    pub fn del(&self, k: &[u8], n: &[u8]) -> bool {
        self.0.is_file() && self.set(k, n, None)
    }
}

/// KIT_VERSION: KIT_LIB/VERSION, else KIT_LIB/../VERSION, else dev (its first line, as $(cat) has it)
pub fn kit_version(lib: &Option<PathBuf>) -> B {
    // (Windows: kit.ps1's $KitLib, the folder kit.ps1 is in (KIT_RS_PS1), else kit-rs.exe's own (lib\\ beside it); its VERSION .Trim()'d)
    let win = if cfg!(windows) && lib.is_none() {
        std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok()).and_then(|f| f.parent().map(|d| d.to_path_buf()))
    } else {
        None
    };
    if let Some(l) = &win {
        for p in [l.join("VERSION"), l.join("../VERSION")] {
            if let Ok(v) = crate::nf::read(&p) {
                return v.trim_ascii().to_vec();
            }
        }
        return b"dev".to_vec();
    }
    let Some(l) = lib else { return b"dev".to_vec() };
    for p in [l.join("VERSION"), l.join("../VERSION")] {
        if let Ok(mut v) = crate::nf::read(&p) {
            while v.last() == Some(&b'\n') || (cfg!(windows) && v.last().is_some_and(|c| c.is_ascii_whitespace())) {
                v.pop(); // (Windows: kit.ps1's .Trim(), a CR LF file's CR too)
            }
            return v;
        }
    }
    b"dev".to_vec()
}

#[cfg(test)]
mod t {
    #[test]
    fn paths() {
        assert_eq!(super::item_path(b"/s", b"skill", b"x").unwrap(), b"/s/skills/x/SKILL.md");
        assert!(super::item_path(b"/s", b"nope", b"x").is_none());
    }
}

/// a name that reaches out of its kind's folder (empty, . or .., a /): find_item finds none, kit sync deletes none (state.tsv's);
/// Windows, as kit.ps1's Find-Item: a \ too, and a . or blank at its end (Windows drops them: x. is x)
pub fn name_out(n: &[u8]) -> bool {
    matches!(n, b"" | b"." | b"..") || n.contains(&b'/') || (cfg!(windows) && (n.contains(&b'\\') || n.ends_with(b".") || n.ends_with(b" ")))
}
