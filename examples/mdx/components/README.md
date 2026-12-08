# MDX components

This example demonstrates how to use Topcoat components inside MDX files.

It shows how to:

- declare a component registry with `mdx_components!`;
- pass children to components from MDX;
- use self-closing and nested component tags.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/components/Cargo.toml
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

- `mdx_components!` maps tag names such as `Callout` to Rust components.
- Each `compile_mdx!` call receives the registry, so every file declares the components it uses.
- The `pages/` directory holds one MDX file per route.

Stop the server by pressing `Ctrl+C`.
