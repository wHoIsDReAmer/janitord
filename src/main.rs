use janitord::{cli::Cli, logging};

use anyhow::Result;
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();
    logging::init();
    cli.run()
}
