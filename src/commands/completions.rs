use clap::{Args, CommandFactory};
use clap_complete::Shell;

use crate::cli::Cli;

#[derive(Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for
    #[arg(value_enum)]
    pub shell: Shell,
}

pub fn run(a: CompletionsArgs) {
    let mut cmd = Cli::command();
    clap_complete::generate(a.shell, &mut cmd, "ff", &mut std::io::stdout());
}
