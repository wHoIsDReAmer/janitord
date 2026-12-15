use std::path::PathBuf;

use anyhow::Result;
use bytesize::ByteSize;
use clap::{ArgGroup, Args};
use jiff::ZonedDateTime;

use super::FilterArgs;
use crate::core::{
    cleanup::{self, Deletion, Outcome},
    scan::scan,
};

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("filter").args(["older_than", "min_size"]).multiple(true)))]
pub struct CleanArgs {
    #[arg(value_name = "DIR", default_value = ".")]
    pub paths: Vec<PathBuf>,

    #[command(flatten)]
    pub filter: FilterArgs,

    #[arg(long, requires = "filter")]
    pub clean: bool,
}

impl CleanArgs {
    pub fn run(&self) -> Result<()> {
        let found = scan(&self.paths)?.elements;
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
