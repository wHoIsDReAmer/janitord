pub mod install;

use std::{fmt::Display, fs, path::PathBuf, thread, time::Duration};

use anyhow::Result;
use bytesize::ByteSize;
use jiff::ZonedDateTime;
use tracing::{debug, error, info, warn};

use crate::core::{cleanup, platform, policy::Policy, scan::scan, trash};

pub struct Daemon {
    roots: Vec<PathBuf>,
    policy: Policy,
    interval: Duration,
    dry_run: bool,
}

impl Daemon {
    pub fn new(roots: Vec<PathBuf>, policy: Policy, interval: Duration, dry_run: bool) -> Self {
        Self {
            roots,
            policy,
            interval,
            dry_run,
        }
    }

    pub fn run(&self) -> ! {
        self.remove_trash();
        loop {
            self.sweep();
            thread::sleep(self.interval);
        }
    }

    pub fn remove_trash(&self) {
        let report = match scan(&self.roots) {
            Ok(report) => report,
            Err(err) => {
                error!("trash scan failed: {err:#}");
                return;
            }
        };

        for path in report.trash {
            let shown = path.display();
            if !trash::is_abandoned(&path) {
                warn!(path = %shown, "kept leftover, owner still running");
                continue;
            }
            if self.dry_run {
                info!(path = %shown, "would remove leftover");
                continue;
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => info!(path = %shown, "removed leftover"),
                Err(err) => error!(path = %shown, "failed to remove leftover: {err:#}"),
            }
        }
    }

    pub fn sweep(&self) {
        for roots in volumes(&self.roots) {
            if let Err(err) = self.sweep_volume(&roots) {
                error!(volume = %roots[0].display(), "sweep failed: {err:#}");
            }
        }
    }

    fn sweep_volume(&self, roots: &[PathBuf]) -> Result<()> {
        let probe = &roots[0];
        let label = probe.display();
        let start = platform::disk_space(probe)?;
        let free = si(start.available);
        let total = si(start.total);

        if !self.policy.should_start(start.available, start.total) {
            debug!(volume = %label, %free, %total, "nothing to do");
            return Ok(());
        }
        info!(volume = %label, %free, %total, "cleaning");

        let found = scan(roots)?.elements;
        let mut targets = cleanup::select(found, &self.policy, &ZonedDateTime::now())?;
        targets.sort_by_key(|element| element.modified);

        let mut freed = 0;
        for element in &targets {
            let estimated = start.available + freed;
            let available = if self.dry_run {
                estimated
            } else {
                platform::disk_space(probe)?.available.max(estimated)
            };

            if self.policy.should_stop(available, start.total) {
                break;
            }

            let path = element.path.display();
            let size = si(element.size);
            if self.dry_run {
                info!(%path, %size, "would delete");
                freed += element.size;
                continue;
            }

            match element.delete() {
                Ok(true) => {
                    freed += element.size;
                    info!(%path, %size, "deleted");
                }
                Ok(false) => warn!(%path, "skipped, in use or changed"),
                Err(err) => error!(%path, "delete failed: {err:#}"),
            }
        }

        let verb = if self.dry_run { "would free" } else { "freed" };
        info!(volume = %label, size = %si(freed), "{verb}");
        Ok(())
    }
}

fn volumes(roots: &[PathBuf]) -> Vec<Vec<PathBuf>> {
    let mut groups: Vec<(Option<u64>, Vec<PathBuf>)> = Vec::new();

    for root in roots {
        let id = platform::volume_id(root);
        match groups
            .iter_mut()
            .find(|(group, _)| id.is_some() && *group == id)
        {
            Some((_, members)) => members.push(root.clone()),
            None => groups.push((id, vec![root.clone()])),
        }
    }

    groups.into_iter().map(|(_, members)| members).collect()
}

fn si(bytes: u64) -> impl Display {
    ByteSize::b(bytes).display().si()
}
