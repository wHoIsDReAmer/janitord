use std::{fs, io, path::Path};

pub struct DiskSpace {
    pub available: u64,
    pub total: u64,
}

pub fn disk_space(path: &Path) -> io::Result<DiskSpace> {
    let stats = fs4::statvfs(path)?;
    Ok(DiskSpace {
        available: stats.available_space(),
        total: stats.total_space(),
    })
}

#[cfg(unix)]
pub fn volume_id(path: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|meta| meta.dev())
}

#[cfg(not(unix))]
pub fn volume_id(_path: &Path) -> Option<u64> {
    None
}

#[cfg(unix)]
pub fn process_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }

    let signaled = unsafe { libc::kill(pid, 0) } == 0;
    signaled || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(unix))]
pub fn process_alive(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
pub fn disk_usage(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks() * 512
}

#[cfg(not(unix))]
pub fn disk_usage(meta: &fs::Metadata) -> u64 {
    meta.len()
}

#[cfg(unix)]
pub fn hardlink_id(meta: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    (meta.nlink() > 1).then(|| meta.ino())
}

#[cfg(not(unix))]
pub fn hardlink_id(_meta: &fs::Metadata) -> Option<u64> {
    None
}
