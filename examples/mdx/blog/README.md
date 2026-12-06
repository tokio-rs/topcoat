# MDX blog

This example demonstrates how to build a blog from a directory of MDX files.

It shows how to:

- scan a directory with `mdx_pages!`;
- register a route for every file;
- list the posts from the generated index.

## Run the example

From the repository root, run:

```sh
cargo run --manifest-path examples/mdx/blog/Cargo.toml
```

The application is served by default at:

```text
http://127.0.0.1:3000/blog
```

Open that address in your browser.

## Test the example

With the application running, check the HTTP status:

```sh
curl --silent --output /dev/null --write-out "%{http_code}\n" http://127.0.0.1:3000/blog
```

The expected output is:

```text
200
```

## How it works

- `mdx_pages!("posts", prefix = "/blog")` compiles every file in `posts/` and registers a route for each.
- `mdx_index_posts()` returns the generated index.
- Subdirectories keep their shape in the route path.
- `.discover()` mounts the routes registered by the macro.

Stop the server by pressing `Ctrl+C`.
