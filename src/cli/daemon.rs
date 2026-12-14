use std::{fs, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use clap::{ArgGroup, Args};
use jiff::{Span, SpanRelativeTo};

use super::FilterArgs;
use crate::daemon::Daemon;

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("filter")
        .args(["older_than", "min_size"])
        .multiple(true)
        .required(true)
))]
pub struct DaemonOptions {
    #[arg(value_name = "DIR", required = true)]
    pub paths: Vec<PathBuf>,

    #[command(flatten)]
    pub filter: FilterArgs,

    #[arg(long, value_name = "RATIO", requires = "stop_at")]
    pub start_below: Option<f64>,

    #[arg(long, value_name = "RATIO", requires = "start_below")]
    pub stop_at: Option<f64>,

    #[arg(long, value_name = "SPAN", default_value = "1h")]
    pub interval: Span,

    #[arg(long)]
    pub dry_run: bool,
}

impl DaemonOptions {
    pub fn daemon(&self) -> Result<Daemon> {
        let mut policy = self.filter.policy();
        if let (Some(start_below), Some(stop_at)) = (self.start_below, self.stop_at) {
            policy = policy.free_space(start_below, stop_at);
        }

        let interval = self
            .interval
            .to_duration(SpanRelativeTo::days_are_24_hours())?;
        let interval = Duration::try_from(interval)?;
        if interval.is_zero() {
            bail!("--interval must be greater than zero");
        }

        Ok(Daemon::new(
            self.paths.clone(),
            policy.build()?,
            interval,
            self.dry_run,
        ))
    }

    pub fn to_args(&self) -> Result<Vec<String>> {
        let mut args = vec!["daemon".to_owned()];

        for path in &self.paths {
            let path = fs::canonicalize(path).with_context(|| path.display().to_string())?;
            let path = path
                .to_str()
                .with_context(|| format!("{} is not valid UTF-8", path.display()))?;
            args.push(path.to_owned());
        }

        if let Some(span) = self.filter.older_than {
            args.extend(["--older-than".to_owned(), span.to_string()]);
        }
        if let Some(size) = self.filter.min_size {
            args.extend(["--min-size".to_owned(), size.as_u64().to_string()]);
        }
        if let (Some(start_below), Some(stop_at)) = (self.start_below, self.stop_at) {
            args.extend([
                "--start-below".to_owned(),
                start_below.to_string(),
                "--stop-at".to_owned(),
                stop_at.to_string(),
            ]);
        }
        args.extend(["--interval".to_owned(), self.interval.to_string()]);
        if self.dry_run {
            args.push("--dry-run".to_owned());
        }

        Ok(args)
    }
}

#[derive(Debug, Args)]
pub struct DaemonArgs {
    #[command(flatten)]
    pub options: DaemonOptions,

    #[arg(long)]
    pub once: bool,
}

impl DaemonArgs {
    pub fn run(&self) -> Result<()> {
        let daemon = self.options.daemon()?;
        if self.once {
            daemon.remove_trash();
            daemon.sweep();
            return Ok(());
        }

        daemon.run()
    }
}
