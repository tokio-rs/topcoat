# Web framework benchmark

Run with the `standard` profile, started 2026-12-01 22:29 UTC at commit `4a5ed69b38e6`. The machine is described under [Setup](#setup). Charts and every individual measurement are in `report.html` next to this file, the raw data in `results.json`. Compare numbers from the same run only.

## Requests per second

Successful requests per second of the median run. Higher is better; the best value of each scenario is in bold. `ERR` marks a measurement with failed requests, `LIMIT` one where the app used more cores than the thread limit allows.

At 64 connections.

| App          | Rendering     | `plaintext` |     `about` |      `home` |  `listing` |    `detail` |   `orders` |  `api-list` | `api-detail` |  `api-cart` |
| ------------ | ------------- | ----------: | ----------: | ----------: | ---------: | ----------: | ---------: | ----------: | -----------: | ----------: |
| Topcoat      | ssr           |     209,347 |     156,256 |     113,360 |     72,024 |      88,577 |     14,627 | **157,702** |      186,383 |     202,141 |
| Axum + Maud  | ssr           | **213,922** | **198,173** | **131,851** | **79,816** | **114,037** | **15,713** |     155,887 |  **194,775** | **205,883** |
| Laravel Rust | ssr           |     156,004 |      66,708 |      28,541 |     16,665 |      28,638 |      2,695 |     105,635 |      137,736 |     133,584 |
| Next.js      | rsc+hydration |      17,257 |       3,368 |       2,017 |      1,220 |       1,726 |        226 |      16,575 |       16,939 |      16,737 |

## Latency

p50 / p99 latency in milliseconds of the median run at 64 connections. Lower is better. Every connection sends its next request as soon as the previous one is answered, so at full load these numbers mostly reflect queueing.

| App          |   `plaintext` |       `about` |        `home` |     `listing` |      `detail` |      `orders` |    `api-list` |  `api-detail` |    `api-cart` |
| ------------ | ------------: | ------------: | ------------: | ------------: | ------------: | ------------: | ------------: | ------------: | ------------: |
| Topcoat      |  0.261 / 1.13 | 0.400 / 0.826 |  0.555 / 1.11 |  0.878 / 1.72 |  0.712 / 1.42 |   4.39 / 8.37 | 0.394 / 0.837 | 0.328 / 0.746 | 0.285 / 0.932 |
| Axum + Maud  |  0.251 / 1.21 | 0.290 / 0.974 | 0.474 / 0.976 |  0.787 / 1.58 |  0.548 / 1.15 |   4.06 / 7.84 | 0.398 / 0.840 | 0.311 / 0.769 |  0.252 / 1.34 |
| Laravel Rust | 0.400 / 0.819 |  0.951 / 1.81 |   2.23 / 4.24 |   3.80 / 7.34 |   2.20 / 4.42 | 23.44 / 44.12 |  0.595 / 1.18 | 0.454 / 0.915 |  0.465 / 1.05 |
| Next.js      |  2.92 / 15.76 | 17.80 / 41.89 | 30.62 / 59.36 | 50.65 / 93.50 | 35.60 / 70.39 |     279 / 407 |  3.25 / 14.75 |  3.21 / 14.00 |  3.17 / 15.06 |

## Resources

Memory is the resident set size (RSS) of the app's whole process tree. Peak memory is the highest over the scenarios at 64 connections; requests per CPU-second and cores busy are the median over them. Measurements that cannot be compared are left out.

| App          |  Startup | Idle memory | Peak memory | Requests per CPU-second | Cores busy |
| ------------ | -------: | ----------: | ----------: | ----------------------: | ---------: |
| Topcoat      | 53.49 ms |     7.5 MiB |    27.6 MiB |                  31,967 |        4.9 |
| Axum + Maud  | 51.28 ms |     6.5 MiB |    31.5 MiB |                  33,311 |        4.7 |
| Laravel Rust | 69.46 ms |    19.8 MiB |    51.8 MiB |                  10,168 |        6.6 |
| Next.js      |   512 ms |   851.6 MiB |     4.3 GiB |                     458 |        7.4 |

## Client payload

What a browser downloads for each page, compressed with brotli. Scripts are the JavaScript and WebAssembly part of the total. Lower is better, but read it together with each app's rendering approach under [Apps](#apps).

| App          | home page | home scripts | detail page | detail scripts |
| ------------ | --------: | -----------: | ----------: | -------------: |
| Topcoat      |  23.2 KiB |     13.3 KiB |    23.9 KiB |       13.3 KiB |
| Axum + Maud  |  10.1 KiB |        666 B |    10.5 KiB |          666 B |
| Laravel Rust |  10.3 KiB |        458 B |    10.7 KiB |          458 B |
| Next.js      | 129.4 KiB |    116.1 KiB |   131.0 KiB |      116.8 KiB |

## Scenarios

| Scenario     | Request                                                                    | Description                                                                 |
| ------------ | -------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `plaintext`  | `GET /health`                                                              | GET /health, the framework floor                                            |
| `about`      | `GET /about`                                                               | Small, mostly static page in the shared layout                              |
| `home`       | `GET /`                                                                    | Hero, category links and 8 featured product cards                           |
| `listing`    | `GET /products?category=outdoor&sort=price-asc&page=1` and 1 more path     | 24 product cards, category sidebar, sort links and pagination               |
| `detail`     | `GET /products/1` and 239 more paths                                       | Product, spec table, reviews, related products, rotating over every product |
| `orders`     | `GET /admin/orders`                                                        | Large page: a table of 500 orders with formatted money and dates            |
| `api-list`   | `GET /api/products?category=outdoor&sort=price-asc&page=1` and 1 more path | JSON for the listing query                                                  |
| `api-detail` | `GET /api/products/1` and 239 more paths                                   | Full product JSON, rotating over every product                              |
| `api-cart`   | `POST /api/cart`                                                           | POST JSON, validate against the catalog, respond with the cart line         |

## Apps

| App              | Language   | Rendering     | Version                                 | Build time | Status                                                      |
| ---------------- | ---------- | ------------- | --------------------------------------- | ---------- | ----------------------------------------------------------- |
| Topcoat          | Rust       | ssr           | topcoat v0.12.1                         | 63.1 s     | ok                                                          |
| Axum + Maud      | Rust       | ssr           | axum v0.8.9                             | 0.1 s      | ok                                                          |
| Leptos           | Rust       | ssr+hydration | -                                       | -          | skipped: missing commands: wasm-bindgen, wasm-opt           |
| Leptos (islands) | Rust       | islands       | -                                       | -          | skipped: missing commands: wasm-bindgen, wasm-opt           |
| Dioxus           | Rust       | ssr+hydration | -                                       | -          | skipped: missing commands: dx, wasm-bindgen, wasm-opt       |
| Laravel Rust     | Rust       | ssr           | laravel-rust v0.1.3                     | 97.4 s     | ok                                                          |
| Next.js          | TypeScript | rsc+hydration | next 16.4.6, react 19.3.0, node v25.6.1 | 10.3 s     | ok                                                          |
| Rails            | Ruby       | ssr           | -                                       | -          | build failed: \`bundle install\` failed with exit status: 1 |
| ASP.NET Core     | C#         | ssr           | -                                       | -          | skipped: missing commands: dotnet                           |
| Go + templ       | Go         | ssr           | -                                       | -          | skipped: missing commands: templ                            |
| Django           | Python     | ssr           | -                                       | -          | skipped: missing commands: uv                               |
| Phoenix          | Elixir     | ssr           | -                                       | -          | skipped: missing commands: mix, elixir, erl, rebar3         |

## Setup

### Configuration

- Profile: `standard`
- Each measurement: 5s warmup, then 1 measured run of 10s
- Connections: 64
- Threads per app: framework default
- Compression: off
- Rust allocator: jemalloc
- Open-loop latency phase: off
- Request timeout: 10s

### Environment

- Operating system: macOS 26.5.1 Tahoe (aarch64), kernel 25.5.0
- CPU: Apple M3, 8 physical, 8 logical cores
- Memory: 16.0 GiB
- Commit: `4a5ed69b38e6f50d768d5e47b1cb30520c0884ac`
- Load generator: oha 1.14.0
- Nix shell: no
- Runner: bench-web 0.12.1

| Tool           | Version                                                                   |
| -------------- | ------------------------------------------------------------------------- |
| `bundle`       | Bundler version 1.17.2                                                    |
| `cargo`        | cargo 1.99.0 (5f94df478 2026-08-27)                                       |
| `cargo-leptos` | cargo-leptos 0.3.7                                                        |
| `go`           | go version go1.25.7 darwin/arm64                                          |
| `node`         | v25.6.1                                                                   |
| `npm`          | 11.9.0                                                                    |
| `pnpm`         | 11.2.2                                                                    |
| `python3`      | Python 3.9.6                                                              |
| `ruby`         | ruby 2.6.10p210 (2022-04-12 revision 67958) \[universal.arm64e-darwin25\] |
| `rustc`        | rustc 1.99.0 (b940084d7 2026-09-28)                                       |
| `tailwindcss`  | tailwindcss v4.1.18                                                       |

