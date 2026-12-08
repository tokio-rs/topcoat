# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.13.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.12.1...topcoat-router-grammar-v0.13.0) - 2026-12-08

### Other

- [**breaking**] redesign view logic for big performance gains ([#626](https://github.com/tokio-rs/topcoat/pull/626))
- *(router)* [**breaking**] arena-style router allocator and faster timers ([#620](https://github.com/tokio-rs/topcoat/pull/620))

## [0.12.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.11.0...topcoat-router-grammar-v0.12.0) - 2026-11-09

### Added

- *(router)* [**breaking**] add named path parameter accessors and href arguments ([#594](https://github.com/tokio-rs/topcoat/pull/594))
- *(router)* [**breaking**] move more router features into the route context ([#588](https://github.com/tokio-rs/topcoat/pull/588))
- [**breaking**] unify macro field parsing and use explicit mail views ([#583](https://github.com/tokio-rs/topcoat/pull/583))
- [**breaking**] require leading `cx: &Cx` and capture context in view macros ([#581](https://github.com/tokio-rs/topcoat/pull/581))
- [**breaking**] lenient macros ([#580](https://github.com/tokio-rs/topcoat/pull/580))
- [**breaking**] add formatting with `topcoat fmt` for all topcoat macros ([#579](https://github.com/tokio-rs/topcoat/pull/579))
- [**breaking**] unify macro syntax ([#571](https://github.com/tokio-rs/topcoat/pull/571))
- *(router)* route context with `#[route(with(...))]` ([#566](https://github.com/tokio-rs/topcoat/pull/566))

### Fixed

- *(view)* allow props and locals to share component names ([#582](https://github.com/tokio-rs/topcoat/pull/582))

## [0.10.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.9.0...topcoat-router-grammar-v0.10.0) - 2026-10-03

### Added

- *(router)* module_param! macro ([#460](https://github.com/tokio-rs/topcoat/pull/460))

### Fixed

- non-deterministic macros ([#485](https://github.com/tokio-rs/topcoat/pull/485))

## [0.9.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.8.1...topcoat-router-grammar-v0.9.0) - 2026-09-24

### Other

- rewrite all docs 3 ([#439](https://github.com/tokio-rs/topcoat/pull/439))
- rewrite all docs ([#435](https://github.com/tokio-rs/topcoat/pull/435))

## [0.8.1](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.8.0...topcoat-router-grammar-v0.8.1) - 2026-09-13

### Added

- *(router)* trailing slash support and automatic redirects ([#407](https://github.com/tokio-rs/topcoat/pull/407))
- *(router)* relative module router routes  ([#406](https://github.com/tokio-rs/topcoat/pull/406))

## [0.8.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.7.0...topcoat-router-grammar-v0.8.0) - 2026-09-09

### Added

- *(runtime)* [**breaking**] replace signal custom syntax with an ordinary rust function ([#384](https://github.com/tokio-rs/topcoat/pull/384))

## [0.7.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.6.2...topcoat-router-grammar-v0.7.0) - 2026-09-04

### Added

- [**breaking**] streaming SSR and `live!` + `emit!` regions ([#373](https://github.com/tokio-rs/topcoat/pull/373))

## [0.6.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.5.0...topcoat-router-grammar-v0.6.0) - 2026-08-17

### Added

- *(router)* `href!` macro ([#350](https://github.com/tokio-rs/topcoat/pull/350))
- *(core)* [**breaking**] specify as_ref manually on memoized functions ([#310](https://github.com/tokio-rs/topcoat/pull/310))
- *(router)* [**breaking**] add not_found macro and no longer run layers and layouts by default on unmatched requests ([#298](https://github.com/tokio-rs/topcoat/pull/298))
- use #[track_caller] where appropriate ([#262](https://github.com/tokio-rs/topcoat/pull/262))
- *(router)* [**breaking**] replace path parameter attribute macro ([#242](https://github.com/tokio-rs/topcoat/pull/242))

### Fixed

- *(router)* reject invalid route signatures at parse time ([#241](https://github.com/tokio-rs/topcoat/pull/241))
- include docs and visibility in routes, procedures, layers ([#232](https://github.com/tokio-rs/topcoat/pull/232))

### Other

- *(router)* [**breaking**] replace handler structs with traits in preparation for href ([#346](https://github.com/tokio-rs/topcoat/pull/346))
- *(router)* rename erased constant for more readable profiler and debugger traces ([#329](https://github.com/tokio-rs/topcoat/pull/329))
- sort imports
- make request and response dedicated modules

## [0.5.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.4.0...topcoat-router-grammar-v0.5.0) - 2026-07-27

### Added

- make page HTTP methods customizable ([#181](https://github.com/tokio-rs/topcoat/pull/181))
- add support for routes that handle multiple (or all) methods ([#180](https://github.com/tokio-rs/topcoat/pull/180))

### Other

- [**breaking**] dedicated router error module ([#183](https://github.com/tokio-rs/topcoat/pull/183))
- [**breaking**] pass layouts the rendered Result<View> instead of a Slot future ([#166](https://github.com/tokio-rs/topcoat/pull/166))

## [0.2.0](https://github.com/tokio-rs/topcoat/compare/topcoat-router-grammar-v0.1.3...topcoat-router-grammar-v0.2.0) - 2026-07-19

### Other

- add annotations to show feature flags in docs.rs ([#127](https://github.com/tokio-rs/topcoat/pull/127))

## [0.0.1](https://github.com/tokio-rs/topcoat/releases/tag/topcoat-router-grammar-v0.0.1) - 2026-07-14

### Other

- initial release
