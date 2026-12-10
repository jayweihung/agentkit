//! What std has on Unix only, and what Windows does instead (#291: kit-rs built for Windows too). On Unix: std's own,
//! nothing changed. On Windows: stand-ins, enough for what kit-rs does there (the rest says 3: kit.ps1 does it).
#[cfg(unix)]
pub use std::os::unix::{
    ffi::OsStrExt,
    fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    process::{parent_id, ExitStatusExt},
};

/// chmod MODE PATH (Windows: no modes, nothing done)
#[cfg(unix)]
pub fn chmod(f: &std::path::Path, mode: u32) -> bool {
    std::fs::set_permissions(f, std::fs::Permissions::from_mode(mode)).is_ok()
}
#[cfg(windows)]
pub fn chmod(_: &std::path::Path, _: u32) -> bool {
    true
}
/// ln -s TO LINK (Windows: kit.ps1 makes its links; kit-rs's kit sync parts are Unix's)
#[cfg(unix)]
pub fn symlink(to: &std::path::Path, l: &std::path::Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, l)
}
#[cfg(windows)]
pub fn symlink(_: &std::path::Path, _: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

/// chmod 600 FILE
#[cfg(unix)]
pub fn private(f: &std::path::Path) -> bool {
    std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o600)).is_ok()
}

#[cfg(windows)]
pub use win::*;
#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::time::UNIX_EPOCH;

    pub trait OsStrExt {
        fn from_bytes(b: &[u8]) -> &Self;
        fn as_bytes(&self) -> &[u8];
    }
    impl OsStrExt for OsStr {
        // shortcut: bytes that are not UTF-8 name no file (kit's names and files are UTF-8); a real WTF-8 path if one ever is not
        fn from_bytes(b: &[u8]) -> &OsStr {
            OsStr::new(std::str::from_utf8(b).unwrap_or("\u{fffd}"))
        }
        fn as_bytes(&self) -> &[u8] {
            self.as_encoded_bytes()
        }
    }

    pub trait MetadataExt {
        fn mtime(&self) -> i64;
        fn mtime_nsec(&self) -> i64;
        /// no root on Windows: never 0
        fn uid(&self) -> u32;
    }
    impl MetadataExt for std::fs::Metadata {
        fn mtime(&self) -> i64 {
            self.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
        }
        fn mtime_nsec(&self) -> i64 {
            self.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.subsec_nanos() as i64)
        }
        fn uid(&self) -> u32 {
            u32::MAX
        }
    }

    /// No x bit on Windows: a file is as runnable as its name says (in_path looks for NAME.exe there).
    pub trait PermissionsExt {
        fn mode(&self) -> u32;
    }
    impl PermissionsExt for std::fs::Permissions {
        fn mode(&self) -> u32 {
            if self.readonly() { 0o555 } else { 0o755 }
        }
    }
    pub trait DirBuilderExt {
        fn mode(&mut self, m: u32) -> &mut Self;
    }
    impl DirBuilderExt for std::fs::DirBuilder {
        fn mode(&mut self, _: u32) -> &mut Self {
            self
        }
    }
    pub trait OpenOptionsExt {
        fn mode(&mut self, m: u32) -> &mut Self;
    }
    impl OpenOptionsExt for std::fs::OpenOptions {
        fn mode(&mut self, _: u32) -> &mut Self {
            self
        }
    }
    pub trait ExitStatusExt {
        fn signal(&self) -> Option<i32>;
    }
    impl ExitStatusExt for std::process::ExitStatus {
        fn signal(&self) -> Option<i32> {
            None
        }
    }
    /// chmod 600 FILE: the user's own folder already keeps it to the user
    pub fn private(_: &std::path::Path) -> bool {
        true
    }

    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        ppid: u32,
        base: i32,
        flags: u32,
        exe: [u16; 260],
    }
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetExitCodeProcess(h: isize, code: *mut u32) -> i32;
        fn GetProcessTimes(h: isize, created: *mut u64, exited: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn GetLastError() -> u32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(h: isize, e: *mut Entry) -> i32;
        fn Process32NextW(h: isize, e: *mut Entry) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    /// The process that started this one (0: not found).
    pub fn parent_id() -> u32 {
        ppid_raw(std::process::id())
    }
    /// kit.ps1's Proc-Parent: P's parent, 0 when none or when it started after P (a newer process with that pid)
    pub fn ppid_of(p: u32) -> u32 {
        let q = ppid_raw(p);
        let t = |x: u32| unsafe {
            let h = OpenProcess(0x1000, 0, x);
            if h == 0 {
                return None;
            }
            let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            ok.then_some(c)
        };
        match (t(q), t(p)) {
            (Some(a), Some(b)) if q != 0 && a <= b => q,
            _ => 0,
        }
    }
    fn ppid_raw(me: u32) -> u32 {
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
            if h == -1 {
                return 0;
            }
            let mut e: Entry = std::mem::zeroed();
            e.size = std::mem::size_of::<Entry>() as u32;
            let mut ok = Process32FirstW(h, &mut e);
            let mut p = 0;
            while ok != 0 {
                if e.pid == me {
                    p = e.ppid;
                    break;
                }
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
            p
        }
    }

    /// kit.ps1's Proc-Alive (Get-Process -Id P): there, and running (another account's, not let in: there too)
    pub fn proc_alive(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
            if h == 0 {
                return GetLastError() == 5; // ERROR_ACCESS_DENIED
            }
            let mut c = 0;
            let ok = GetExitCodeProcess(h, &mut c) != 0 && c == 259; // STILL_ACTIVE
            CloseHandle(h);
            ok
        }
    }
    /// kit.ps1's Proc-Start on Windows: when it started, UTC, yyyy-MM-ddTHH:mm:ss.fffZ (none: not known)
    pub fn proc_start(pid: u32) -> Option<String> {
        let ft = unsafe {
            let h = OpenProcess(0x1000, 0, pid);
            if h == 0 {
                return None;
            }
            let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            if !ok || c == 0 {
                return None;
            }
            c
        };
        let ms = (ft / 10_000) as i64 - 11_644_473_600_000; // (100 ns since 1601 → ms since 1970)
        let (day, t) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
        // days since 1970 → year, month, day (civil_from_days)
        let z = day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        Some(format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000))
    }

    #[repr(C)]
    struct Tm([i32; 9]);
    extern "C" {
        fn _time64(t: *mut i64) -> i64;
        fn _localtime64_s(tm: *mut Tm, t: *const i64) -> i32;
        fn _mkgmtime64(tm: *mut Tm) -> i64;
    }
    /// date +%z in seconds: local time now minus UTC
    pub fn utc_offset() -> i64 {
        unsafe {
            let t = _time64(std::ptr::null_mut());
            let mut tm = Tm([0; 9]);
            if _localtime64_s(&mut tm, &t) != 0 {
                return 0;
            }
            _mkgmtime64(&mut tm) - t
        }
    }

    /// date +F at T, local time: %Y %m %d %H %M %S %u %F %s %z %% (others: none, as a date that fails)
    pub fn strftime(t: i64, f: &str) -> Option<String> {
        let mut tm = Tm([0; 9]);
        let off = unsafe {
            if _localtime64_s(&mut tm, &t) != 0 {
                return None;
            }
            let mut g = Tm(tm.0);
            _mkgmtime64(&mut g) - t
        };
        let [sec, min, hour, mday, mon, year, wday, ..] = tm.0;
        let mut o = String::new();
        let mut it = f.chars();
        while let Some(c) = it.next() {
            if c != '%' {
                o.push(c);
                continue;
            }
            match it.next()? {
                'Y' => o += &(year + 1900).to_string(),
                'm' => o += &format!("{:02}", mon + 1),
                'd' => o += &format!("{mday:02}"),
                'H' => o += &format!("{hour:02}"),
                'M' => o += &format!("{min:02}"),
                'S' => o += &format!("{sec:02}"),
                'u' => o += &(if wday == 0 { 7 } else { wday }).to_string(),
                'F' => o += &format!("{}-{:02}-{mday:02}", year + 1900, mon + 1),
                's' => o += &t.to_string(),
                'z' => o += &format!("{}{:02}{:02}", if off < 0 { '-' } else { '+' }, off.abs() / 3600, off.abs() / 60 % 60),
                '%' => o.push('%'),
                _ => return None,
            }
        }
        Some(o)
    }
}
