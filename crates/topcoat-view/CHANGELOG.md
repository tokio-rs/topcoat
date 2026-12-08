# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.13.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.12.1...topcoat-view-v0.13.0) - 2026-12-08

### Other

- more performance improvements ([#632](https://github.com/tokio-rs/topcoat/pull/632))
- [**breaking**] redesign view logic for big performance gains ([#626](https://github.com/tokio-rs/topcoat/pull/626))

## [0.12.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.11.0...topcoat-view-v0.12.0) - 2026-11-09

### Added

- [**breaking**] require leading `cx: &Cx` and capture context in view macros ([#581](https://github.com/tokio-rs/topcoat/pull/581))
- [**breaking**] lenient macros ([#580](https://github.com/tokio-rs/topcoat/pull/580))
- [**breaking**] add formatting with `topcoat fmt` for all topcoat macros ([#579](https://github.com/tokio-rs/topcoat/pull/579))
- *(router)* route context with `#[route(with(...))]` ([#566](https://github.com/tokio-rs/topcoat/pull/566))
- *(core)* [**breaking**] unify `app_context` and `request_context` into one `context` ([#562](https://github.com/tokio-rs/topcoat/pull/562))

### Fixed

- *(view)* allow props and locals to share component names ([#582](https://github.com/tokio-rs/topcoat/pull/582))

### Other

- fix docs

## [0.11.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.10.0...topcoat-view-v0.11.0) - 2026-10-24

### Added

- *(ui)* [**breaking**] add popover component and reusable floating utilities, add `element_id(cx)` ([#516](https://github.com/tokio-rs/topcoat/pull/516))

### Fixed

- *(view)* recursion limit checking Send bound on big views ([#515](https://github.com/tokio-rs/topcoat/pull/515))
- *(view)* improve component go-to-definition ([#502](https://github.com/tokio-rs/topcoat/pull/502))

### Other

- format

## [0.10.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.9.0...topcoat-view-v0.10.0) - 2026-10-03

### Fixed

- non-deterministic macros ([#485](https://github.com/tokio-rs/topcoat/pull/485))
- *(cli)* `cargo topcoat` not working ([#480](https://github.com/tokio-rs/topcoat/pull/480))
- *(view)* rust analyzer auto completions breaking when the current rust code macro input is invalid ([#457](https://github.com/tokio-rs/topcoat/pull/457))

### Other

- restructure repository documentation ([#454](https://github.com/tokio-rs/topcoat/pull/454))
- *(router)* use module router as the recommended example router ([#453](https://github.com/tokio-rs/topcoat/pull/453))

## [0.9.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.8.1...topcoat-view-v0.9.0) - 2026-09-24

### Added

- *(runtime)* support websocket connection scoped to shards ([#445](https://github.com/tokio-rs/topcoat/pull/445))
- *(runtime)* add WebSocket connections for streaming live updates ([#443](https://github.com/tokio-rs/topcoat/pull/443))
- *(runtime)* make procedure and shard paths customizable ([#441](https://github.com/tokio-rs/topcoat/pull/441))
- *(view)* suspense mode ([#436](https://github.com/tokio-rs/topcoat/pull/436))
- *(view)* improved `suspense` behavior, dedicated error boundary view, refactor ([#432](https://github.com/tokio-rs/topcoat/pull/432))
- *(view)* stable region IDs across rerenders ([#427](https://github.com/tokio-rs/topcoat/pull/427))
- *(router)* `client_ip(cx)` accessor and trusted proxies ([#425](https://github.com/tokio-rs/topcoat/pull/425))
- *(ui)* sidebar component ([#419](https://github.com/tokio-rs/topcoat/pull/419))
- *(runtime)* better reactivity support for (Topcoat-) UI components ([#418](https://github.com/tokio-rs/topcoat/pull/418))
- *(view)* [**breaking**] new way to specify identities (`#[key(...)]` and `cx.keyed(...)`) ([#410](https://github.com/tokio-rs/topcoat/pull/410))

### Other

- rewrite all docs 3 ([#439](https://github.com/tokio-rs/topcoat/pull/439))
- rewrite all docs ([#435](https://github.com/tokio-rs/topcoat/pull/435))

## [0.8.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.7.0...topcoat-view-v0.8.0) - 2026-09-09

### Added

- *(runtime)* [**breaking**] track signals in shards / pages ([#391](https://github.com/tokio-rs/topcoat/pull/391))
- *(runtime)* persistent signal identity and state ([#388](https://github.com/tokio-rs/topcoat/pull/388))
- *(runtime)* [**breaking**] replace signal custom syntax with an ordinary rust function ([#384](https://github.com/tokio-rs/topcoat/pull/384))

## [0.7.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.6.2...topcoat-view-v0.7.0) - 2026-09-04

### Added

- [**breaking**] streaming SSR and `live!` + `emit!` regions ([#373](https://github.com/tokio-rs/topcoat/pull/373))

### Other

- *(view)* remove `itoa` dependency in favor of `format_into` ([#366](https://github.com/tokio-rs/topcoat/pull/366))
- upgrade to rust 1.98 ([#367](https://github.com/tokio-rs/topcoat/pull/367))

## [0.6.2](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.6.1...topcoat-view-v0.6.2) - 2026-08-18

### Fixed

- *(view)* make control-flow futures own their pattern bindings ([#360](https://github.com/tokio-rs/topcoat/pull/360))

## [0.6.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.5.0...topcoat-view-v0.6.0) - 2026-08-17

### Added

- *(core)* stable component identity system ([#328](https://github.com/tokio-rs/topcoat/pull/328))
- *(core)* [**breaking**] make Cx detachable, remove CxBuilder ([#322](https://github.com/tokio-rs/topcoat/pull/322))
- *(view)* improve new arena rendering system ([#319](https://github.com/tokio-rs/topcoat/pull/319))
- *(view)* concurrent rendering ([#317](https://github.com/tokio-rs/topcoat/pull/317))
- implement NodeViewParts and AttributeValueViewParts for Cow<'static, str> ([#306](https://github.com/tokio-rs/topcoat/pull/306))
- use #[track_caller] where appropriate ([#262](https://github.com/tokio-rs/topcoat/pull/262))

### Fixed

- *(core)* keep macro bodies intact when formatting rust snippets ([#273](https://github.com/tokio-rs/topcoat/pull/273))
- *(view)* allow keyword element names ([#274](https://github.com/tokio-rs/topcoat/pull/274))

### Other

- *(view)* add promoted str optimization to avoid allocations ([#330](https://github.com/tokio-rs/topcoat/pull/330))
- *(view)* refactor new rendering system part 2 ([#320](https://github.com/tokio-rs/topcoat/pull/320))
- *(view)* add docs about concurrent rendering
- *(view)* add lowering step to high-level intermediate representation ([#316](https://github.com/tokio-rs/topcoat/pull/316))
- *(view)* consume view when rendering to improve performance ([#312](https://github.com/tokio-rs/topcoat/pull/312))
- sort imports
- make request and response dedicated modules

## [0.5.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.4.0...topcoat-view-v0.5.0) - 2026-07-27

### Added

- [**breaking**] improve boolean attribute behavior and docs ([#179](https://github.com/tokio-rs/topcoat/pull/179))
- boxed components for cyclic component definition ([#176](https://github.com/tokio-rs/topcoat/pull/176))

### Other

- fix outdated documentation ([#211](https://github.com/tokio-rs/topcoat/pull/211))
- improve view macro docs

## [0.4.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.3.1...topcoat-view-v0.4.0) - 2026-07-22

### Added

- add Alpine AJAX integration and example ([#158](https://github.com/tokio-rs/topcoat/pull/158))

### Fixed

- pretty printer forcing newline in empty html elements ([#161](https://github.com/tokio-rs/topcoat/pull/161))
- remove zmij, improve floating point formatting ([#156](https://github.com/tokio-rs/topcoat/pull/156))

## [0.3.1](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.3.0...topcoat-view-v0.3.1) - 2026-07-20

### Fixed

- signal comment xss vulnerability ([#154](https://github.com/tokio-rs/topcoat/pull/154))

## [0.2.0](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.1.3...topcoat-view-v0.2.0) - 2026-07-19

### Other

- add annotations to show feature flags in docs.rs ([#127](https://github.com/tokio-rs/topcoat/pull/127))

## [0.1.2](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.1.1...topcoat-view-v0.1.2) - 2026-07-17

### Added

- status code and headers in pages and layouts ([#120](https://github.com/tokio-rs/topcoat/pull/120))

## [0.0.4](https://github.com/tokio-rs/topcoat/compare/topcoat-view-v0.0.3...topcoat-view-v0.0.4) - 2026-07-15

### Other

- dtolnay itoa and zmij ([#102](https://github.com/tokio-rs/topcoat/pull/102))

## [0.0.1](https://github.com/tokio-rs/topcoat/releases/tag/topcoat-view-v0.0.1) - 2026-07-14

### Other

- initial release
