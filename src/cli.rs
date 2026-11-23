use std::path::PathBuf;

use anyhow::Result;
use bytesize::ByteSize;
use clap::{ArgGroup, Args, Parser, Subcommand};
use jiff::{Span, ZonedDateTime};

use crate::core::{
    cleanup::{self, Deletion, Outcome},
    policy::Policy,
    scan::scan,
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
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Scan(ScanArgs),
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("filter").args(["older_than", "min_size"]).multiple(true)))]
pub struct ScanArgs {
    #[arg(value_name = "DIR", default_value = ".")]
    pub paths: Vec<PathBuf>,

    #[arg(long, value_name = "SPAN")]
    pub older_than: Option<Span>,

    #[arg(long, value_name = "SIZE")]
    pub min_size: Option<ByteSize>,

    #[arg(long, requires = "filter")]
    pub clean: bool,
}

impl ScanArgs {
    pub fn has_filter(&self) -> bool {
        self.older_than.is_some() || self.min_size.is_some()
    }

    pub fn policy(&self) -> Result<Policy> {
        let mut builder = Policy::builder();

        if let Some(span) = self.older_than {
            builder = builder.old_threshold(span);
        }

        if let Some(size) = self.min_size {
            builder = builder.size_threshold(size.as_u64());
        }

        builder.build()
    }

    pub fn run(&self) -> Result<()> {
        let found = scan(&self.paths)?;
        let targets = if self.has_filter() {
            cleanup::select(found, &self.policy()?, &ZonedDateTime::now())?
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
