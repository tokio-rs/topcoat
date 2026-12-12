mod app;
// Registry components are copied in full, including parts this demo does not use.
#[allow(dead_code)]
mod components;
mod db;
// Toasty's derive macros generate code that uses underscore-prefixed items.
#[allow(clippy::used_underscore_items)]
mod features;
mod seed;

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "toasty") {
        // Toasty 0.12's standalone CLI locates the package via `cargo metadata`, so
        // select the demo explicitly. It also needs its own runtime, hence the thread.
        args.next();
        let cli_args = std::iter::once("toasty".to_owned())
            .chain(std::iter::once("-p".to_owned()))
            .chain(std::iter::once("admin".to_owned()))
            .chain(args)
            .collect::<Vec<_>>();
        let result = std::thread::spawn(move || toasty_cli::run_from(cli_args)).join();
        if let Err(error) = result.expect("the Toasty CLI does not panic") {
            eprintln!("{error:#}");
            std::process::exit(1);
        }
        return;
    }

    let db = db::connect().await.unwrap();

    db::migrate(&db).await.unwrap();
    seed::seed(&db).await.unwrap();

    topcoat::start(app::router().with(db).build())
        .await
        .unwrap();
}
