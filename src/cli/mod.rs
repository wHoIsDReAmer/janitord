mod clean;
mod daemon;
mod filter;
mod install;

use anyhow::Result;
use clap::{Parser, Subcommand};

pub use clean::CleanArgs;
pub use daemon::{DaemonArgs, DaemonOptions};
pub use filter::FilterArgs;
pub use install::InstallArgs;

#[derive(Debug, Parser)]
#[command(version = "0.1.1")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    pub fn run(self) -> Result<()> {
        match self.command {
            Command::Clean(args) => args.run(),
            Command::Daemon(args) => args.run(),
            Command::Install(args) => args.run(),
            Command::Uninstall => crate::daemon::install::uninstall(),
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Clean(CleanArgs),
    Daemon(DaemonArgs),
    Install(InstallArgs),
    Uninstall,
}
