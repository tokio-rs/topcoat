# MDX simple

This example demonstrates how to render two MDX files as pages with `compile_mdx!`.

It shows how to:

- compile MDX files at build time with `compile_mdx!`;
- use the macro as the body of a `#[page]` handler;
- register pages with `Router::builder().page(...)`.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/simple/Cargo.toml
```

The application is served by default at:

```text
http://127.0.0.1:3000
```

Open that address in your browser.

## Test the example

With the application running, check the HTTP status:

```sh
curl --silent --output /dev/null --write-out "%{http_code}\n" http://127.0.0.1:3000/
```

The expected output is:

```text
200
```

## How it works

- `compile_mdx!("pages/home.mdx")` reads the file at build time and expands to the same expression as `view!`.
- Paths are relative to the crate's `Cargo.toml`.
- `#[page("/")]` and `#[page("/about")]` register the two handlers.

Stop the server by pressing `Ctrl+C`.
