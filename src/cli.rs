use std::{path::PathBuf, time::Duration};

use anyhow::{Result, bail};
use bytesize::ByteSize;
use clap::{ArgGroup, Args, Parser, Subcommand};
use jiff::{Span, SpanRelativeTo, ZonedDateTime};

use crate::{
    core::{
        cleanup::{self, Deletion, Outcome},
        policy::{Policy, PolicyBuilder},
        scan::scan,
    },
    daemon::Daemon,
};

#[derive(Debug, Parser)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    pub fn run(self) -> Result<()> {
        match self.command {
            Command::Scan(args) => args.run(),
            Command::Daemon(args) => args.run(),
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Scan(ScanArgs),
    Daemon(DaemonArgs),
}

#[derive(Debug, Args)]
pub struct FilterArgs {
    #[arg(long, value_name = "SPAN")]
    pub older_than: Option<Span>,

    #[arg(long, value_name = "SIZE")]
    pub min_size: Option<ByteSize>,
}

impl FilterArgs {
    pub fn is_set(&self) -> bool {
        self.older_than.is_some() || self.min_size.is_some()
    }

    pub fn policy(&self) -> PolicyBuilder {
        let mut builder = Policy::builder();

        if let Some(span) = self.older_than {
            builder = builder.old_threshold(span);
        }

        if let Some(size) = self.min_size {
            builder = builder.size_threshold(size.as_u64());
        }

        builder
    }
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("filter").args(["older_than", "min_size"]).multiple(true)))]
pub struct ScanArgs {
    #[arg(value_name = "DIR", default_value = ".")]
    pub paths: Vec<PathBuf>,

    #[command(flatten)]
    pub filter: FilterArgs,

    #[arg(long, requires = "filter")]
    pub clean: bool,
}

impl ScanArgs {
    pub fn run(&self) -> Result<()> {
        let found = scan(&self.paths)?;
        let targets = if self.filter.is_set() {
            cleanup::select(found, &self.filter.policy().build()?, &ZonedDateTime::now())?
        } else {
            found
        };

        if !self.clean {
            for element in &targets {
                println!(
                    "{:>10}  {:<6?}  {}",
                    ByteSize::b(element.size).display().si().to_string(),
                    element.kind,
                    element.path.display()
                );
            }
            return Ok(());
        }

        for Deletion { element, outcome } in cleanup::delete_all(&targets) {
            let path = element.path.display();
            match outcome {
                Outcome::Deleted => println!("deleted  {path}"),
                Outcome::Skipped => println!("skipped  {path} (in use or changed)"),
                Outcome::Failed(err) => eprintln!("failed   {path}: {err:#}"),
            }
        }

        Ok(())
    }
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("filter")
        .args(["older_than", "min_size"])
        .multiple(true)
        .required(true)
))]
pub struct DaemonArgs {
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
    pub once: bool,

    #[arg(long)]
    pub dry_run: bool,
}

impl DaemonArgs {
    pub fn run(&self) -> Result<()> {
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

        let daemon = Daemon::new(self.paths.clone(), policy.build()?, interval, self.dry_run);
        if self.once {
            daemon.sweep();
            return Ok(());
        }

        daemon.run()
    }
}
