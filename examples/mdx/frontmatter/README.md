# MDX frontmatter

This example demonstrates how to deserialize frontmatter into your own type.

It shows how to:

- pass `frontmatter = Type` to `mdx_pages!`;
- read the typed value with `MdxIndexEntry::meta`;
- mix YAML and TOML frontmatter in one directory.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/frontmatter/Cargo.toml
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

- The `mdx-frontmatter` feature lets the macro deserialize each page's frontmatter into `BlogPostMeta`.
- A page whose frontmatter does not match the type panics on first use, naming the file.
- Run `cargo test --manifest-path examples/mdx/frontmatter/Cargo.toml` to check the index.

Stop the server by pressing `Ctrl+C`.
