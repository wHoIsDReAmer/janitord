use bytesize::ByteSize;
use clap::Args;
use jiff::Span;

use crate::core::policy::{Policy, PolicyBuilder};

#[derive(Debug, Args)]
pub struct FilterArgs {
    #[arg(long, value_name = "SPAN", alias = "ot")]
    pub older_than: Option<Span>,

    #[arg(long, value_name = "SIZE", alias = "s")]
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
