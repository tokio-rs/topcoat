# MDX docs site

This example demonstrates how to render documentation pages with MDX features such as footnotes and heading IDs.

It shows how to:

- use reference links, footnotes, and heading IDs;
- replace elements with `overrides` and wrap pages with `wrapper`;
- wrap pages in a layout component.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/docs-site/Cargo.toml
```

The application is served by default at:

```text
http://127.0.0.1:3000/code-blocks
```

Open that address in your browser.

## Test the example

With the application running, check the HTTP status:

```sh
curl --silent --output /dev/null --write-out "%{http_code}\n" http://127.0.0.1:3000/code-blocks
```

The expected output is:

```text
200
```

## How it works

- Each file in `pages/` is compiled by `compile_mdx!` and served from its own route.
- A `#[layout("/")]` wraps every page with the navigation.

Stop the server by pressing `Ctrl+C`.
