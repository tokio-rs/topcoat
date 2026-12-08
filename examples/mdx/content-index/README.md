# MDX content index

This example demonstrates how to build tag pages and a sitemap from the content index.

It shows how to:

- read `title`, `date`, `excerpt`, and `tags` from the index;
- deserialize extra frontmatter fields yourself;
- serve a sitemap from a `#[route]` handler.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/content-index/Cargo.toml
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

- `mdx_pages!` builds a compile-time index of every page.
- Entries carry the raw frontmatter and its syntax, so the example deserializes extra fields with its own type.
- `/tags/{tag}` lists the posts with a tag, and `/sitemap.xml` lists every page.

Stop the server by pressing `Ctrl+C`.
