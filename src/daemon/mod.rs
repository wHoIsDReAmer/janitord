pub mod install;

use std::{fmt::Display, fs, path::PathBuf, thread, time::Duration};

use anyhow::Result;
use bytesize::ByteSize;
use jiff::ZonedDateTime;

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
                eprintln!("{} trash scan failed: {err:#}", stamp());
                return;
            }
        };

        for path in report.trash {
            if !trash::is_abandoned(&path) {
                println!("{} kept {} (owner still running)", stamp(), path.display());
                continue;
            }
            if self.dry_run {
                println!("{} would remove leftover {}", stamp(), path.display());
                continue;
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => println!("{} removed leftover {}", stamp(), path.display()),
                Err(err) => eprintln!("{} failed {}: {err:#}", stamp(), path.display()),
            }
        }
    }

    pub fn sweep(&self) {
        for roots in volumes(&self.roots) {
            if let Err(err) = self.sweep_volume(&roots) {
                eprintln!("{} {}: {err:#}", stamp(), roots[0].display());
            }
        }
    }

    fn sweep_volume(&self, roots: &[PathBuf]) -> Result<()> {
        let probe = &roots[0];
        let label = probe.display();
        let start = platform::disk_space(probe)?;
        let space = format!("{} free of {}", si(start.available), si(start.total));

        if !self.policy.should_start(start.available, start.total) {
            println!("{} {label}: {space}, nothing to do", stamp());
            return Ok(());
        }
        println!("{} {label}: {space}, cleaning", stamp());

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
            if self.dry_run {
                println!("{} would delete {} {path}", stamp(), si(element.size));
                freed += element.size;
                continue;
            }

            match element.delete() {
                Ok(true) => {
                    freed += element.size;
                    println!("{} deleted {} {path}", stamp(), si(element.size));
                }
                Ok(false) => println!("{} skipped {path} (in use or changed)", stamp()),
                Err(err) => eprintln!("{} failed {path}: {err:#}", stamp()),
            }
        }

        let verb = if self.dry_run { "would free" } else { "freed" };
        println!("{} {label}: {verb} {}", stamp(), si(freed));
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

fn stamp() -> impl Display {
    ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S")
}

fn si(bytes: u64) -> impl Display {
    ByteSize::b(bytes).display().si()
}
