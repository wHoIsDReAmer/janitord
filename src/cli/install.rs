use anyhow::Result;
use clap::Args;

use super::DaemonOptions;
use crate::daemon::install;

#[derive(Debug, Args)]
pub struct InstallArgs {
    #[command(flatten)]
    pub options: DaemonOptions,
}

impl InstallArgs {
    pub fn run(&self) -> Result<()> {
        self.options.daemon()?;
        install::install(&self.options.to_args()?)
    }
}
