# MDX pages

This example demonstrates how to register a directory of MDX files as routes and list them.

It shows how to:

- scan a directory with `mdx_pages!`;
- share one component registry across every file;
- render the generated index as a listing.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/mdx-pages/Cargo.toml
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

- `mdx_pages!` registers a page per file in `pages/`.
- The `components` argument applies to every scanned file.
- `mdx_index_pages()` returns one entry per page.

Stop the server by pressing `Ctrl+C`.
