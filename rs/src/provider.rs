//! Atomic records for provider state.
use std::path::Path;

fn linked(path: &Path) -> bool {
    match path.symlink_metadata() {
        Ok(m) => {
            #[cfg(windows)]
            if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 {
                return true;
            }
            m.file_type().is_symlink()
        }
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Unlike dotfile updates, a handoff must never follow a link.
pub(crate) fn write_record(dir: &Path, name: &str, data: &[u8]) -> bool {
    use std::io::Write;
    if !dir.is_dir()
        || linked(dir)
        || dir.parent().is_some_and(linked)
        || name.is_empty()
        || name.starts_with('.')
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    {
        return false;
    }
    let dest = dir.join(name);
    if linked(&dest) {
        return false;
    }
    let tmp = dir.join(format!(".{name}.{}", std::process::id()));
    let mut opt = crate::nf::OpenOptions::new();
    opt.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opt, 0o600);
    let Ok(mut file) = opt.open(&tmp) else {
        return false;
    };
    let ok = file.write_all(data).is_ok();
    drop(file);
    if ok && !linked(&dest) && crate::nf::rename(&tmp, &dest).is_ok() {
        return true;
    }
    let _ = crate::nf::remove_file(tmp);
    false
}
