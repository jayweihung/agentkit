//! std::fs for all of kit, but that in the folders of kit's a GPT in its sandbox may write in (<conf>/notes, <conf>/memory, the pages
//! cells show: fence.rs) no link is followed, wherever on the way it is: kit writes there outside any sandbox, and a link left under the name it is about
//! to write (history.tmp, a card's own file, the folder of all cards) would have it write GPT's words over a file GPT cannot reach.
//! Each folder below <conf> (or agent-page's) is opened from the one above it, so none can be made a link in between. Everywhere else, and on
//! Windows (no such sandbox): std's own. Nothing in kit calls std::fs for these (the test below).
#[cfg(not(unix))]
pub use std::fs::{copy, create_dir, create_dir_all, hard_link, read, read_dir, read_to_string, remove_dir, remove_dir_all, remove_file, rename, set_permissions, write, File, OpenOptions};
#[cfg(unix)]
pub use unix::*;
/// where what is open is (its name may have been a link): not asked on Windows, no such sandbox
#[cfg(not(unix))]
pub fn real(_: &std::fs::File) -> Option<std::path::PathBuf> {
    None
}
/// F to be read, never waited for (a pipe under that name)
#[cfg(not(unix))]
pub fn open_now(f: &std::path::Path) -> std::io::Result<std::fs::File> {
    File::open(f)
}

/// (Windows: nothing there is moved for a sandbox's cell)
#[cfg(not(unix))]
pub struct Held;
#[cfg(not(unix))]
impl Held {
    pub fn of(_: &std::path::Path) -> std::io::Result<Held> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
    pub fn take(&self, _: &std::path::Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
    pub fn back(&self, _: &std::path::Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// F's first N bytes, no more of it read; cut there, the letter it is cut in is left out whole
pub fn read_some(f: impl AsRef<std::path::Path>, n: usize) -> std::io::Result<Vec<u8>> {
    let mut v = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(File::open(f)?, n as u64), &mut v)?;
    if v.len() == n {
        let i = v.iter().rposition(|c| c & 0xc0 != 0x80).unwrap_or(0);
        let long = v.get(i).map_or(0, |c| match c.leading_ones() { 0 => 1, x => x as usize });
        if i + long > n {
            v.truncate(i);
        }
    }
    Ok(v)
}

#[cfg(unix)]
mod unix {
    use std::ffi::{c_char, CStr, CString, OsStr, OsString};
    use std::io::{Error, ErrorKind, Read, Result, Write};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::{Component, Path, PathBuf};
    use std::{fs, sync::OnceLock};

    extern "C" {
        fn openat(d: i32, f: *const c_char, how: i32, ...) -> i32;
        fn mkdirat(d: i32, f: *const c_char, mode: u32) -> i32;
        fn unlinkat(d: i32, f: *const c_char, how: i32) -> i32;
        fn renameat(d: i32, f: *const c_char, to: i32, t: *const c_char) -> i32;
    }
    #[cfg(target_os = "macos")]
    mod c {
        pub const CWD: i32 = -2;
        pub const RMDIR: i32 = 0x80;
        pub const APPEND: i32 = 0x8;
        pub const CREAT: i32 = 0x200;
        pub const EXCL: i32 = 0x800;
        pub const CLOEXEC: i32 = 0x100_0000;
        pub const DIRECTORY: i32 = 0x10_0000;
    }
    #[cfg(not(target_os = "macos"))]
    mod c {
        pub const CWD: i32 = -100;
        pub const RMDIR: i32 = 0x200;
        pub const APPEND: i32 = 0x400;
        pub const CREAT: i32 = 0x40;
        pub const EXCL: i32 = 0x80;
        pub const CLOEXEC: i32 = 0x8_0000;
        pub const DIRECTORY: i32 = if cfg!(any(target_arch = "arm", target_arch = "aarch64")) { 0x4000 } else { 0x1_0000 };
    }
    /// (NONBLOCK: a pipe left under that name would hold kit there)
    const SAFE: i32 = crate::os::NOFOLLOW_NONBLOCK | c::CLOEXEC;

    /// a folder GPT cannot write in (kit's own, as it is said and where it really is; agent-page's), and those in it that it can
    type Open = (PathBuf, &'static [&'static str]);
    const OPEN: &[&str] = &["notes", "memory"];
    fn conf() -> &'static [Open] {
        static C: OnceLock<Vec<Open>> = OnceLock::new();
        C.get_or_init(|| {
            let c = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
                Some(v) => PathBuf::from(v),
                None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
            };
            let page = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page");
            [(c, OPEN), (page, &[".pages", "pages"][..])].into_iter().flat_map(|(c, o)| fs::canonicalize(&c).ok().filter(|r| *r != c).into_iter().chain([c]).map(move |c| (c, o))).collect()
        })
    }
    #[cfg(test)]
    thread_local!(pub(super) static MINE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) });

    /// F in one of those folders: kit's own folder, and the names from there
    fn inside(f: &Path) -> Option<(PathBuf, Vec<OsString>)> {
        let at = |c: &Path, open: &[&str]| {
            let r = f.strip_prefix(c).ok()?;
            let first = r.components().next()?;
            // (and each tab's own memory: tabs/<tab>/memory)
            let own = || open == OPEN && first.as_os_str() == "tabs" && r.components().nth(2).is_some_and(|x| x.as_os_str() == "memory");
            (open.iter().any(|o| first.as_os_str() == *o) || own()).then(|| (c.to_path_buf(), r.components().map(|x| x.as_os_str().to_owned()).collect::<Vec<_>>()))
        };
        #[cfg(test)]
        if let Some(x) = MINE.with(|m| m.borrow().as_deref().and_then(|c| at(c, OPEN))) {
            return Some(x);
        }
        conf().iter().find_map(|(c, o)| at(c, o))
    }
    /// where what is open is (its name may have been a link)
    #[cfg(target_os = "macos")]
    pub fn real(f: &fs::File) -> Option<PathBuf> {
        extern "C" {
            fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        }
        const F_GETPATH: i32 = 50;
        let mut b = [0u8; 1024]; // (MAXPATHLEN)
        let ok = unsafe { fcntl(f.as_raw_fd(), F_GETPATH, b.as_mut_ptr()) } != -1;
        let n = CStr::from_bytes_until_nul(&b).ok().filter(|n| ok && !n.is_empty())?;
        Some(PathBuf::from(OsStr::from_bytes(n.to_bytes())))
    }
    #[cfg(not(target_os = "macos"))]
    pub fn real(f: &fs::File) -> Option<PathBuf> {
        fs::read_link(format!("/proc/self/fd/{}", f.as_raw_fd())).ok().filter(|p| p.is_absolute())
    }
    /// F to be read, never waited for: a pipe under that name would hold kit there (inside() ones: SAFE has it)
    pub fn open_now(f: &Path) -> Result<fs::File> {
        if inside(f).is_some() {
            return File::open(f);
        }
        fs::OpenOptions::new().read(true).custom_flags(crate::os::NONBLOCK).open(f)
    }
    fn name(n: &OsStr) -> Result<CString> {
        // (.. would be out of the folder again)
        if Path::new(n).components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(Error::new(ErrorKind::InvalidInput, "..：不接受"));
        }
        CString::new(n.as_bytes()).map_err(|_| ErrorKind::InvalidInput.into())
    }
    fn full(f: &Path) -> Result<CString> {
        CString::new(f.as_os_str().as_bytes()).map_err(|_| ErrorKind::InvalidInput.into())
    }
    fn said(r: i32) -> Result<()> {
        if r < 0 { Err(Error::last_os_error()) } else { Ok(()) }
    }
    fn open_at(d: &fs::File, n: &CStr, how: i32, mode: u32) -> Result<fs::File> {
        loop {
            let r = unsafe { openat(d.as_raw_fd(), n.as_ptr(), how | SAFE, mode) };
            if r >= 0 {
                return Ok(unsafe { fs::File::from_raw_fd(r) });
            }
            let e = Error::last_os_error();
            if e.kind() != ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
    /// the folder NAMES' last one is in, opened one from the other, no link on the way; and that last name. MAKE: those not there made
    fn way(conf: &Path, names: &[OsString], make: bool) -> Result<(fs::File, CString)> {
        let (last, up) = names.split_last().ok_or(ErrorKind::InvalidInput)?;
        let last = name(last)?;
        let mut d = fs::File::open(conf)?;
        for n in up {
            let n = name(n)?;
            d = match open_at(&d, &n, c::DIRECTORY, 0) {
                Err(e) if make && e.kind() == ErrorKind::NotFound => {
                    dir_at(&d, &n)?;
                    open_at(&d, &n, c::DIRECTORY, 0)?
                }
                x => x?,
            };
        }
        Ok((d, last))
    }
    /// N made in D, or there already (whatever it is: opened as a folder after)
    fn dir_at(d: &fs::File, n: &CStr) -> Result<()> {
        match said(unsafe { mkdirat(d.as_raw_fd(), n.as_ptr(), 0o777) }) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
            x => x,
        }
    }

    /// std::fs::OpenOptions, but for where it opens
    #[derive(Clone, Debug)]
    pub struct OpenOptions {
        std: fs::OpenOptions,
        read: bool,
        write: bool,
        append: bool,
        truncate: bool,
        create: bool,
        create_new: bool,
        mode: u32,
    }
    macro_rules! set {
        ($($x:ident)*) => { $(pub fn $x(&mut self, v: bool) -> &mut Self { self.std.$x(v); self.$x = v; self })* };
    }
    impl OpenOptions {
        #[allow(clippy::new_without_default)]
        pub fn new() -> Self {
            OpenOptions { std: fs::OpenOptions::new(), read: false, write: false, append: false, truncate: false, create: false, create_new: false, mode: 0o666 }
        }
        set!(read write append truncate create create_new);
        pub fn open<P: AsRef<Path>>(&self, f: P) -> Result<fs::File> {
            let Some((conf, names)) = inside(f.as_ref()) else { return self.std.open(f) };
            let (w, made) = (self.write || self.append, self.create || self.create_new);
            if (!self.read && !w) || (!w && (made || self.truncate)) || (self.append && self.truncate) {
                return Err(ErrorKind::InvalidInput.into());
            }
            let mut how = if !w { 0 } else if self.read { 2 } else { 1 };
            for (on, x) in [(self.append, c::APPEND), (made, c::CREAT), (self.create_new, c::EXCL)] {
                how |= if on { x } else { 0 };
            }
            let (d, n) = way(&conf, &names, false)?;
            let h = open_at(&d, &n, how, self.mode)?;
            // (no pipe, no device; a folder only to look at. Emptied after that is known)
            let t = h.metadata()?.file_type();
            if !(t.is_file() || (t.is_dir() && !w)) {
                return Err(Error::new(ErrorKind::InvalidInput, "不是一般的檔案"));
            }
            if self.truncate && !self.create_new {
                h.set_len(0)?;
            }
            Ok(h)
        }
    }
    impl OpenOptionsExt for OpenOptions {
        fn mode(&mut self, m: u32) -> &mut Self {
            self.std.mode(m);
            self.mode = m;
            self
        }
        /// (in those folders: never needed, SAFE's are given)
        fn custom_flags(&mut self, x: i32) -> &mut Self {
            self.std.custom_flags(x);
            self
        }
    }
    pub struct File;
    impl File {
        pub fn open<P: AsRef<Path>>(f: P) -> Result<fs::File> {
            OpenOptions::new().read(true).open(f)
        }
        pub fn create<P: AsRef<Path>>(f: P) -> Result<fs::File> {
            OpenOptions::new().write(true).create(true).truncate(true).open(f)
        }
        pub fn create_new<P: AsRef<Path>>(f: P) -> Result<fs::File> {
            OpenOptions::new().read(true).write(true).create_new(true).open(f)
        }
        pub fn options() -> OpenOptions {
            OpenOptions::new()
        }
    }

    pub fn read<P: AsRef<Path>>(f: P) -> Result<Vec<u8>> {
        if inside(f.as_ref()).is_none() {
            return fs::read(f);
        }
        let mut v = Vec::new();
        File::open(f)?.read_to_end(&mut v).map(|_| v)
    }
    pub fn read_to_string<P: AsRef<Path>>(f: P) -> Result<String> {
        if inside(f.as_ref()).is_none() {
            return fs::read_to_string(f);
        }
        let mut v = String::new();
        File::open(f)?.read_to_string(&mut v).map(|_| v)
    }
    pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(f: P, x: C) -> Result<()> {
        if inside(f.as_ref()).is_none() {
            return fs::write(f, x);
        }
        File::create(f)?.write_all(x.as_ref())
    }
    pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(a: P, b: Q) -> Result<u64> {
        if inside(a.as_ref()).is_none() && inside(b.as_ref()).is_none() {
            return fs::copy(a, b);
        }
        let mut r = File::open(a)?;
        let m = r.metadata()?;
        if !m.is_file() {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut w = File::create(b)?;
        w.set_permissions(m.permissions())?;
        std::io::copy(&mut r, &mut w)
    }
    pub fn set_permissions<P: AsRef<Path>>(f: P, m: fs::Permissions) -> Result<()> {
        if inside(f.as_ref()).is_none() {
            return fs::set_permissions(f, m);
        }
        File::open(f)?.set_permissions(fs::Permissions::from_mode(m.mode()))
    }
    /// (its names alone may come from elsewhere, had the folder been changed right then: each is opened from here again)
    pub fn read_dir<P: AsRef<Path>>(f: P) -> Result<fs::ReadDir> {
        if let Some((conf, names)) = inside(f.as_ref()) {
            let (d, n) = way(&conf, &names, false)?;
            open_at(&d, &n, c::DIRECTORY, 0)?;
        }
        fs::read_dir(f)
    }
    pub fn create_dir<P: AsRef<Path>>(f: P) -> Result<()> {
        let Some((conf, names)) = inside(f.as_ref()) else { return fs::create_dir(f) };
        let (d, n) = way(&conf, &names, false)?;
        said(unsafe { mkdirat(d.as_raw_fd(), n.as_ptr(), 0o777) })
    }
    pub fn create_dir_all<P: AsRef<Path>>(f: P) -> Result<()> {
        let Some((conf, names)) = inside(f.as_ref()) else { return fs::create_dir_all(f) };
        if !conf.is_dir() {
            fs::create_dir_all(&conf)?;
        }
        let (d, n) = way(&conf, &names, true)?;
        dir_at(&d, &n)?;
        open_at(&d, &n, c::DIRECTORY, 0).map(|_| ())
    }
    fn unlink(conf: &Path, names: &[OsString], how: i32) -> Result<()> {
        let (d, n) = way(conf, names, false)?;
        said(unsafe { unlinkat(d.as_raw_fd(), n.as_ptr(), how) })
    }
    pub fn remove_file<P: AsRef<Path>>(f: P) -> Result<()> {
        let Some((conf, names)) = inside(f.as_ref()) else { return fs::remove_file(f) };
        unlink(&conf, &names, 0)
    }
    pub fn remove_dir<P: AsRef<Path>>(f: P) -> Result<()> {
        let Some((conf, names)) = inside(f.as_ref()) else { return fs::remove_dir(f) };
        unlink(&conf, &names, c::RMDIR)
    }
    /// not in the config: nothing there is made this way
    pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(a: P, b: Q) -> Result<()> {
        if inside(a.as_ref()).is_some() || inside(b.as_ref()).is_some() {
            return Err(std::io::ErrorKind::Unsupported.into());
        }
        fs::hard_link(a, b)
    }
    pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(a: P, b: Q) -> Result<()> {
        let one = |f: &Path| match inside(f) {
            Some((conf, names)) => way(&conf, &names, false).map(|(d, n)| (Some(d), n)),
            None => full(f).map(|n| (None, n)),
        };
        if inside(a.as_ref()).is_none() && inside(b.as_ref()).is_none() {
            return fs::rename(a, b);
        }
        let ((da, na), (db, nb)) = (one(a.as_ref())?, one(b.as_ref())?);
        let fd = |d: &Option<fs::File>| d.as_ref().map_or(c::CWD, |d| d.as_raw_fd());
        said(unsafe { renameat(fd(&da), na.as_ptr(), fd(&db), nb.as_ptr()) })
    }
    /// a folder as it was when it was looked at, to be taken away from where a cell writes: by the folder it lies in, opened from the
    /// top with no link on the way, not by its path again (any name on that may be a link by then, to another of that name), and
    /// only if it is that very folder (#1536)
    pub struct Held {
        up: fs::File,
        name: CString,
        it: (u64, u64),
    }
    impl Held {
        pub fn of(d: &Path) -> Result<Held> {
            let names: Vec<OsString> = d.strip_prefix("/").map_err(|_| ErrorKind::InvalidInput)?.components().map(|c| c.as_os_str().to_owned()).collect();
            let (up, name) = way(Path::new("/"), &names, false)?;
            let m = open_at(&up, &name, c::DIRECTORY, 0)?.metadata()?;
            Ok(Held { up, name, it: (m.dev(), m.ino()) })
        }
        /// moved to TO, in a folder no cell writes. Another one under that name is put back where it was, and nothing is taken
        pub fn take(&self, to: &Path) -> Result<()> {
            let t = full(to)?;
            said(unsafe { renameat(self.up.as_raw_fd(), self.name.as_ptr(), c::CWD, t.as_ptr()) })?;
            if fs::symlink_metadata(to).is_ok_and(|m| (m.dev(), m.ino()) == self.it) {
                return Ok(());
            }
            self.back(to)?;
            Err(Error::other("它被換掉了"))
        }
        pub fn back(&self, from: &Path) -> Result<()> {
            let t = full(from)?;
            said(unsafe { renameat(c::CWD, t.as_ptr(), self.up.as_raw_fd(), self.name.as_ptr()) })
        }
    }
    /// taken out to a folder GPT cannot write in, then deleted there: no name on the way is GPT's any more. In the sandbox itself
    /// that folder is shut (nothing can be made in it), and what kit could reach by a link is no more than GPT could; out of it a
    /// folder that cannot be taken out stays
    pub fn remove_dir_all<P: AsRef<Path>>(f: P) -> Result<()> {
        if inside(f.as_ref()).is_none() {
            return fs::remove_dir_all(f);
        }
        let out = conf()[0].0.join("ctx");
        #[cfg(test)]
        let out = MINE.with(|m| m.borrow().as_ref().map(|c| c.join("ctx"))).unwrap_or(out);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let to = out.join(format!(".gone-{}-{t}", std::process::id()));
        let shut = |e: Error| matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem);
        if fs::create_dir_all(&out).and_then(|_| fs::create_dir(&to)).is_err_and(shut) {
            return fs::remove_dir_all(f);
        }
        let to = to.join("d");
        let r = rename(f.as_ref(), &to).and_then(|_| fs::remove_dir_all(&to));
        let _ = to.parent().map(fs::remove_dir);
        r
    }
}

#[cfg(test)]
mod t {
    /// nothing in kit goes round it
    #[test]
    fn all_through_here() {
        fn go(d: &std::path::Path, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    go(&e, bad);
                    continue;
                }
                if e.extension().is_none_or(|x| x != "rs") || e.file_name().is_some_and(|n| n == "nf.rs") {
                    continue;
                }
                let t = std::fs::read_to_string(&e).unwrap();
                for (i, l) in t.lines().enumerate() {
                    let l = l.trim_start();
                    let of = |x: &str, w: &[&str]| l.split(x).skip(1).any(|r| w.iter().any(|w| r.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))));
                    let own = ["read", "read_to_string", "write", "copy", "rename", "remove_file", "remove_dir", "remove_dir_all", "create_dir", "create_dir_all", "read_dir", "set_permissions", "OpenOptions::new", "File::open", "File::create", "File::create_new", "File::options"];
                    if !l.starts_with("//") && (of("std::fs::", &own) || of(" fs::", &own) || of("(fs::", &own) || l.contains(".read_dir()")) {
                        bad.push(format!("{}:{}: {l}", e.display(), i + 1));
                    }
                }
            }
        }
        let mut bad = vec![];
        go(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
        assert!(bad.is_empty(), "用 crate::nf 的（nf.rs 開頭寫了為什麼）：\n{}", bad.join("\n"));
    }

    /// (#1536) a name on the way made a link once it was looked at: what lies there is not touched
    #[cfg(unix)]
    #[test]
    fn held_by_what_it_is_not_by_its_path() {
        let d = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("kit-nf-held-{}", std::process::id()));
        for x in ["wt/Documents", "other/Documents", "kit"] {
            std::fs::create_dir_all(d.join(x)).unwrap();
            std::fs::write(d.join(x).join("f"), x).unwrap();
        }
        let (w, to) = (d.join("wt/Documents"), d.join("kit/gone"));
        let h = super::Held::of(&w).unwrap();
        std::fs::rename(d.join("wt"), d.join("aside")).unwrap();
        std::os::unix::fs::symlink(d.join("other"), d.join("wt")).unwrap();
        assert!(super::Held::of(&w).is_err());
        h.take(&to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("f")).unwrap(), "wt/Documents");
        assert!(d.join("other/Documents/f").exists());
        h.back(&to).unwrap();
        assert!(d.join("aside/Documents/f").exists() && !to.exists());
        // another folder, or a link, under its very name
        std::fs::rename(d.join("aside/Documents"), d.join("aside/was")).unwrap();
        std::fs::create_dir(d.join("aside/Documents")).unwrap();
        assert!(h.take(&to).is_err() && d.join("aside/Documents").is_dir() && !to.exists());
        std::fs::remove_dir(d.join("aside/Documents")).unwrap();
        std::os::unix::fs::symlink(d.join("other/Documents"), d.join("aside/Documents")).unwrap();
        assert!(h.take(&to).is_err() && d.join("aside/Documents").is_symlink() && d.join("other/Documents/f").exists() && to.symlink_metadata().is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn some_of_it() {
        let f = std::env::temp_dir().join(format!("kit-nf-some-{}", std::process::id()));
        std::fs::write(&f, "a記b😀").unwrap();
        let v: Vec<String> = [0, 1, 2, 3, 4, 5, 6, 8, 9, 20].iter().map(|n| String::from_utf8(super::read_some(&f, *n).unwrap()).unwrap()).collect();
        std::fs::remove_file(&f).unwrap();
        assert_eq!(v, ["", "a", "a", "a", "a記", "a記b", "a記b", "a記b", "a記b😀", "a記b😀"]);
    }

    #[cfg(unix)]
    #[test]
    fn no_link_followed() {
        use super::*;
        use std::os::unix::fs::{symlink, OpenOptionsExt, PermissionsExt};
        let d = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("kit-nf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (c, o) = (d.join("conf"), d.join("out"));
        std::fs::create_dir_all(&c).unwrap();
        std::fs::create_dir_all(o.join("dir/in")).unwrap();
        std::fs::write(o.join("rc"), "mine\n").unwrap();
        std::fs::write(o.join("dir/in/x"), "mine\n").unwrap();
        unix::MINE.with(|m| *m.borrow_mut() = Some(c.clone()));
        let n = c.join("notes");
        // as std's, where there is no link
        create_dir_all(n.join("tasks/1")).unwrap();
        create_dir_all(n.join("tasks/1")).unwrap();
        write(n.join("a"), "one two").unwrap();
        write(n.join("a"), "one\n").unwrap();
        OpenOptions::new().append(true).create(true).open(n.join("a")).and_then(|mut f| std::io::Write::write_all(&mut f, b"two\n")).unwrap();
        assert_eq!((read(n.join("a")).unwrap(), read_to_string(n.join("a")).unwrap().len()), (b"one\ntwo\n".to_vec(), 8));
        assert!(File::create_new(n.join("a")).is_err() && read(n.join("no")).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound));
        assert_eq!(copy(n.join("a"), n.join("b")).unwrap(), 8);
        rename(n.join("b"), n.join("tasks/b")).unwrap();
        rename(n.join("tasks/b"), d.join("b")).unwrap();
        rename(d.join("b"), n.join("b")).unwrap();
        set_permissions(n.join("b"), std::fs::Permissions::from_mode(0o600)).unwrap();
        OpenOptions::new().write(true).create_new(true).mode(0o640).open(n.join("m")).unwrap();
        let mode = |f: &str| n.join(f).metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("b"), mode("m") & 0o600, read_dir(&n).unwrap().count()), (0o600, 0o600, 4));
        write(n.join("tasks/1/x"), "").unwrap();
        assert!(remove_dir(n.join("tasks/1")).is_err() && create_dir(n.join("tasks")).is_err());
        remove_dir_all(n.join("tasks/1")).unwrap();
        assert!(!n.join("tasks/1").exists() && std::fs::read_dir(c.join("ctx")).unwrap().count() == 0);
        assert!(remove_dir_all(n.join("tasks/1")).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound));
        // a link to a file, to a folder on the way, to nothing yet; a pipe; and ..
        symlink(o.join("rc"), n.join("rc")).unwrap();
        symlink(o.join("dir"), n.join("dir")).unwrap();
        symlink(o.join("new"), n.join("new")).unwrap();
        symlink(o.join("dir"), c.join("memory")).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(n.join("pipe")).status().unwrap().success());
        for f in ["notes/rc", "notes/dir/in/x", "notes/dir/y", "notes/new", "notes/pipe", "notes/../../out/rc", "memory/in/x", "memory/z"].map(|x| c.join(x)) {
            let mut a = OpenOptions::new();
            assert!(read(&f).is_err() && read_to_string(&f).is_err() && write(&f, "GPT\n").is_err() && copy(n.join("a"), &f).is_err(), "{f:?}");
            assert!(a.append(true).create(true).open(&f).is_err() && set_permissions(&f, std::fs::Permissions::from_mode(0o777)).is_err(), "{f:?}");
            assert!(File::create(&f).is_err() && copy(&f, n.join("got")).is_err() && !n.join("got").exists(), "{f:?}");
        }
        for f in ["notes/dir", "notes/dir/in", "memory", "memory/in"].map(|x| c.join(x)) {
            assert!(read_dir(&f).is_err() && create_dir_all(f.join("more")).is_err() && create_dir(f.join("more")).is_err() && remove_file(f.join("x")).is_err() && rename(n.join("a"), f.join("a")).is_err(), "{f:?}");
        }
        assert!(remove_dir_all(n.join("dir/in")).is_err());
        // (the link itself is taken away or replaced, not what it is to)
        rename(n.join("a"), n.join("rc")).unwrap();
        remove_file(n.join("new")).unwrap();
        remove_dir_all(n.join("dir")).unwrap();
        assert!(!n.join("rc").is_symlink() && !n.join("dir").is_symlink());
        assert_eq!((std::fs::read(o.join("rc")).unwrap(), std::fs::read(o.join("dir/in/x")).unwrap()), (b"mine\n".to_vec(), b"mine\n".to_vec()));
        assert!(std::fs::read_dir(&o).unwrap().count() == 2 && std::fs::read_dir(o.join("dir")).unwrap().count() == 1);
        // elsewhere in kit's folder: as ever
        symlink(o.join("rc"), c.join("rc")).unwrap();
        write(c.join("rc"), "yours\n").unwrap();
        assert_eq!(read(o.join("rc")).unwrap(), b"yours\n");
        unix::MINE.with(|m| *m.borrow_mut() = None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
