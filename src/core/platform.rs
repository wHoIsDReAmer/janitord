use std::fs;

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
