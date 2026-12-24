//! `pptdif`: the command line over the `pptdif` library. The process boundary,
//! the JSON envelope, release checks, and upgrades are `dif-cli`'s, shared with
//! `xldif` and `docdif`.

mod cli;
mod commands;
mod output;
mod powerpoint;
mod warnings;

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

/// The stack a command runs on. Reading, comparing, and drawing a deck go one
/// deeper for each group in a group, and a part may nest almost as many as it
/// may nest elements (`dif_core::xml::MAX_DEPTH`). That takes about the 1 MB
/// that Windows gives the main thread; this leaves room in any build.
const COMMAND_STACK: usize = 16 << 20;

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
        std::thread::Builder::new()
            .name("command".to_owned())
            .stack_size(COMMAND_STACK)
            .spawn(move || commands::run(self.command))
            .map_err(|e| Failure::new("io_error", format!("cannot start the command: {e}"), None))?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
}

fn main() -> ExitCode {
    dif_cli::main::<Cli>()
}
