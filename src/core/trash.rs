use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process,
};

use crate::core::platform;

const MARKER: &str = ".janitord-deleting-";

pub fn path_for(artifact: &Path) -> PathBuf {
    let mut name = artifact.file_name().unwrap_or_default().to_os_string();
    name.push(format!("{MARKER}{}", process::id()));
    artifact.with_file_name(name)
}

pub fn owner(name: &OsStr) -> Option<u32> {
    let (artifact, pid) = name.to_str()?.rsplit_once(MARKER)?;
    if artifact.is_empty() || pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    pid.parse().ok()
}

pub fn is_abandoned(path: &Path) -> bool {
    path.file_name()
        .and_then(owner)
        .is_some_and(|pid| pid == process::id() || !platform::process_alive(pid))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::owner;

    #[test]
    fn owner_parses_only_trash_names() {
        assert_eq!(
            owner(OsStr::new("target.janitord-deleting-4821")),
            Some(4821)
        );
        assert_eq!(
            owner(OsStr::new("node_modules.janitord-deleting-7")),
            Some(7)
        );
        assert_eq!(owner(OsStr::new("target")), None);
        assert_eq!(owner(OsStr::new(".janitord-deleting-12")), None);
        assert_eq!(owner(OsStr::new("target.janitord-deleting-")), None);
        assert_eq!(owner(OsStr::new("target.janitord-deleting-12x")), None);
        assert_eq!(owner(OsStr::new("target.janitord-deleting-+12")), None);
    }
}
