//! `pptdif`: the command line over the `pptdif` library. The process boundary,
//! the JSON envelope, release checks, and upgrades are `dif-cli`'s, shared with
//! `xldif` and `docdif`.

mod cli;
mod commands;
mod powerpoint;

use std::path::PathBuf;
use std::process::ExitCode;

use dif_cli::{App, Failure, Output, Tool};

use crate::cli::{Cli, Command};

const APP: App = App {
    name: "pptdif",
    version: env!("CARGO_PKG_VERSION"),
    repository: "cpaikr/pptdif",
    env: "PPTDIF",
    noun: "presentation",
    archive_target: option_env!("PPTDIF_ARCHIVE_TARGET"),
};

impl Tool for Cli {
    const APP: App = APP;

    fn name(&self) -> &'static str {
        self.command.name()
    }

    fn pretty(&self) -> bool {
        self.pretty
    }

    fn files_beside_a_check(&self) -> Option<Vec<PathBuf>> {
        match &self.command {
            Command::Compare { base, other, output, .. } => {
                Some([Some(base), Some(other), output.as_ref()].into_iter().flatten().cloned().collect())
            }
            // Agents run `inspect` and `text` in bulk while they read a deck;
            // `version` and `upgrade` report releases themselves.
            Command::Inspect { .. } | Command::Text { .. } | Command::Version { .. } | Command::Upgrade { .. } => None,
        }
    }

    fn run(self) -> Result<Output, Failure> {
        commands::run(self.command)
    }
}

fn main() -> ExitCode {
    dif_cli::main::<Cli>()
}
