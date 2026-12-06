# MDX GitHub Flavored Markdown

This example demonstrates how to render GFM tables, task lists, and strikethrough.

It shows how to:

- write GFM in an MDX file;
- replace code blocks with a component;
- render the result through a layout.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/gfm/Cargo.toml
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

- `compile_mdx!` parses GFM extensions by default.
- `pages/index.mdx` shows the supported syntax.

Stop the server by pressing `Ctrl+C`.
