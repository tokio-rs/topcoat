use std::collections::HashMap;

use clap::Args;
use topcoat_runtime::{ClientTypeId, RawClientType, RawExpr};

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

    let raw_types = RawClientType::find_in_binary(&bytes);
    let types = Types(raw_types.iter().map(|ty| (ty.id(), ty)).collect());
    for expr in RawExpr::find_in_binary(&bytes) {
        let params: Vec<_> = expr
            .captures()
            .iter()
            .map(|(name, ty)| format!("{name}: {}", types.name(*ty)))
            .collect();
        println!(
            "expr {}  |{}| {}",
            expr.id(),
            params.join(", "),
            expr.source(),
        );
    }
    println!();
    for ty in &raw_types {
        println!("type {}  {}{}", ty.id(), ty.path(), types.args(ty));
    }
}

/// The types found in a binary.
struct Types<'a>(HashMap<ClientTypeId, &'a RawClientType>);

impl Types<'_> {
    /// Writes a type like in Rust code, without the modules it is in.
    fn name(&self, id: ClientTypeId) -> String {
        let Some(ty) = self.0.get(&id) else {
            return format!("<missing type {id}>");
        };
        let name = ty.path().rsplit("::").next().unwrap_or_default();
        format!("{name}{}", self.args(ty))
    }

    /// Writes the type arguments of a type, or nothing if it has none.
    fn args(&self, ty: &RawClientType) -> String {
        if ty.args().is_empty() {
            return String::new();
        }
        let args: Vec<_> = ty.args().iter().map(|arg| self.name(*arg)).collect();
        format!("<{}>", args.join(", "))
    }
}
