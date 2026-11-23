use janitord::cli::Cli;

use anyhow::Result;
use clap::Parser;

fn main() -> Result<()> {
    Cli::parse().run()
}
