# MDX overrides

This example demonstrates how to replace HTML elements with your own components.

It shows how to:

- pass `overrides` to `compile_mdx!`;
- compare an overridden page with a plain one.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/overrides/Cargo.toml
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

- `/` renders `pages/index.mdx` with element overrides.
- `/plain` renders the same content without them.

Stop the server by pressing `Ctrl+C`.
