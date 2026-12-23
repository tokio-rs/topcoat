mod list;

use clap::{Args, Subcommand};

#[derive(Args)]
pub struct RuntimeCommand {
    #[command(subcommand)]
    command: RuntimeSubcommand,
}

#[derive(Subcommand)]
enum RuntimeSubcommand {
    /// List the client code embedded in the binary produced by cargo
    List(list::ListArgs),
}

impl RuntimeCommand {
    pub async fn run(self) {
        match self.command {
            RuntimeSubcommand::List(args) => list::run(args).await,
        }
    }
}
