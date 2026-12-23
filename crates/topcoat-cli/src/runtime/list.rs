use clap::Args;
use topcoat_runtime::{RawClientType, RawExpr};

use crate::common::cargo::{BuildFlags, BuildOpts};

#[derive(Args)]
pub(super) struct ListArgs {
    #[command(flatten)]
    build: BuildFlags,
}

pub(super) async fn run(args: ListArgs) {
    let (_, bytes) = BuildOpts::from(args.build)
        .build_and_read(|_, _| {})
        .await
        .unwrap_or_else(|e| e.print_and_exit());

    for expr in RawExpr::find_in_binary(&bytes) {
        println!("expr {}  {}", expr.id(), expr.source());
    }
    for ty in RawClientType::find_in_binary(&bytes) {
        print!("type {}  {}", ty.id(), ty.path());
        for arg in ty.args() {
            print!(" [{arg}]");
        }
        println!();
    }
}
