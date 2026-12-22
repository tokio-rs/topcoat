# Manual setup

Set up a Topcoat app by adding dependencies and writing its entry point yourself. To generate a configured app instead, follow [Getting started](https://github.com/tokio-rs/topcoat/blob/main/docs/getting_started.md).

## Create a project

Create a Cargo binary project:

```sh
cargo new hello-world
cd hello-world
```

Add `topcoat` and `tokio`:

```sh
cargo add topcoat
cargo add tokio --features rt-multi-thread,macros
```

## Add a page

Replace `src/main.rs` with:

```rust,standalone_crate
use topcoat::{
    Result,
    context::Cx,
    router::{module_router, page},
    view::{View, component, view},
};

#[tokio::main]
async fn main() {
    topcoat::start(module_router!().build()).await.unwrap();
}

#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <!DOCTYPE html>
        <html>
            <head>
                <title>"Hello world"</title>
                topcoat::dev::script()
            </head>
            <body>
                hello(name: "World")
            </body>
        </html>
    })
}

#[component]
async fn hello(cx: &Cx, name: &str) -> Result<impl View> {
    Ok(view! {
        <h1>"Hello, " (name) "!"</h1>
    })
}
```

`module_router!()` collects the module's pages and uses its enclosing module as `/`, so `home` serves the root URL. `topcoat::start` runs the HTTP server. The `hello` component renders the heading, and `topcoat::dev::script()` lets the development server refresh the page after a rebuild.

Run `cargo run` and open <http://127.0.0.1:3000>. You should see **Hello, World!**.

To add `/about`, declare `mod about;` in `main.rs` and put a `#[page]` handler in `src/about.rs`. See the [module routing guide](crate::router::module_router) for nested modules, layouts, and path parameters.

## Run the development server

Install the Topcoat CLI for automatic rebuilds:

```sh
cargo install topcoat-cli
```

Make sure Cargo's binary directory is on your `PATH` so you can run `topcoat`. You can also invoke it as `cargo topcoat`.

Stop the app if it is still running, then run this from the project root:

```sh
topcoat dev
```

The dev server builds and starts the app, then rebuilds it when source files change. Pages that include `topcoat::dev::script()` update when the new build is ready. Press `r` in the terminal to rebuild manually.

To override the bind address, set `HOST` and `PORT` before running:

```sh
HOST=0.0.0.0 PORT=8080 topcoat dev
```

The dev server waits until no file has changed for 50 milliseconds before it rebuilds. If your editor or tools save files in slower bursts and trigger several rebuilds, set a longer wait in milliseconds with `TOPCOAT_DEV_DEBOUNCE_MS`:

```sh
TOPCOAT_DEV_DEBOUNCE_MS=300 topcoat dev
```

For ways to reduce rebuild times, see the Cargo book's [build performance chapter](https://doc.rust-lang.org/cargo/guide/build-performance.html).

## Add features

Add features as your app needs them. The [asset guide](crate::asset) explains bundling and serving files, the [runtime guide](crate::runtime) covers browser interactivity, and the [Tailwind guide](crate::tailwind) shows how to compile and load a stylesheet.

Choose your next topic from the [guide index](https://github.com/tokio-rs/topcoat/tree/main#learn-topcoat).
