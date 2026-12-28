use clap::{Args, CommandFactory, ValueEnum};
use clap_complete::{generate, Generator, Shell};
use clap_complete_nushell::Nushell;

use crate::cli::Cli;

#[derive(Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for
    #[arg(value_enum)]
    pub shell: Target,
}

/// `clap_complete::Shell` has no nushell variant, so we list the shells ourselves.
#[derive(Clone, Copy, ValueEnum)]
pub enum Target {
    Bash,
    Elvish,
    Fish,
    Nushell,
    #[value(name = "powershell")]
    PowerShell,
    Zsh,
}

pub fn run(a: CompletionsArgs) {
    match a.shell {
        Target::Bash => print(Shell::Bash),
        Target::Elvish => print(Shell::Elvish),
        Target::Fish => print(Shell::Fish),
        Target::Nushell => print(Nushell),
        Target::PowerShell => print(Shell::PowerShell),
        Target::Zsh => print(Shell::Zsh),
    }
}

fn print(generator: impl Generator) {
    generate(generator, &mut Cli::command(), "ff", &mut std::io::stdout());
}
